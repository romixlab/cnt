mod cargo_config;
mod elf_cmd;
mod logs;
mod probe;
mod run;
mod target;

use anstream::{eprintln, println};
use anyhow::{Context, bail};
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use cnt_core::{Counters, Storage};
use cnt_view::{Format, output, theme};
use elf_cmd::ElfCommand;
use logs::LogOptions;
use probe::ProbeOptions;
use std::path::{Path, PathBuf};
use std::time::Duration;
use target::ProbeSource;

const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("GIT_SHA"),
    ", commit ",
    env!("BUILD_TIME"),
    ")"
);

#[derive(Parser)]
#[command(version = VERSION)]
#[command(propagate_version = true)]
#[command(color = clap::ColorChoice::Auto)]
#[command(
    about = "Command line interface for the embedded counters crate. https://crates.io/crates/cnt"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    /// Output format of `list`, `read` and `reset`. JSON goes to stdout, diagnostics to stderr
    #[arg(long, global = true, value_enum, default_value_t, env = "CNT_FORMAT")]
    pub format: Format,
}

impl Cli {
    /// Apply the colour theme and parse arguments.
    ///
    /// The theme is downgraded at runtime depending on the terminal's capabilities,
    /// so it is applied here rather than via `#[command(styles = ...)]`.
    pub fn parse_styled() -> Self {
        let matches = Self::command().styles(theme().clap.clone()).get_matches();
        match Self::from_arg_matches(&matches) {
            Ok(cli) => cli,
            Err(err) => err.exit(),
        }
    }
}

#[derive(Args)]
pub(crate) struct Elf {
    /// Path to the firmware ELF file. If omitted, the ELF with the build id the target runs (WW_ELF_PATH,
    /// ~/.cache/ww/elf, target/), found from the most recently built binary of the cargo project in the current
    /// directory, or outside a cargo project from the ELFs added with `cnt elf add`
    elf_path: Option<PathBuf>,
}

impl Elf {
    /// The ELF path given on the command line, or the newest one built in the current cargo project.
    pub fn resolve(&self) -> anyhow::Result<PathBuf> {
        match &self.elf_path {
            Some(path) => Ok(path.clone()),
            None => {
                let path = cnt_core::elf::newest_target_binary()?;
                let (hint, style) = (theme().hint, theme().path);
                eprintln!("{hint}Using ELF{hint:#} {style}{}{style:#}", path.display());
                Ok(path)
            }
        }
    }

    fn given(&self) -> bool {
        self.elf_path.is_some()
    }
}

#[derive(Args)]
pub(crate) struct Check {
    /// Use the ELF although the target runs other firmware (its build id differs)
    #[arg(long)]
    force: bool,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// List counters
    List(Elf),
    /// Read counters from a connected target using probe-rs
    Read {
        /// Keep reading and print counters whose value changed together with defmt logs, until interrupted. All
        /// counters are printed first, lower values are reported as a reset if all counters of the buffer went down,
        /// and as a decrease otherwise
        #[arg(long)]
        watch: bool,
        /// Time between reads in watch mode, in milliseconds
        #[arg(long, default_value_t = 100, requires = "watch")]
        interval: u64,
        #[command(flatten)]
        elf: Elf,
        #[command(flatten)]
        check: Check,
        #[command(flatten)]
        probe: ProbeOptions,
        #[command(flatten)]
        log: LogOptions,
    },
    /// Flash the firmware, restart the target and show defmt logs and counter changes as `read --watch` does, until
    /// interrupted. Can be used as a cargo runner instead of probe-rs: `runner = "cnt run --chip <CHIP>"`
    Run {
        /// Show the TUI instead
        #[arg(long)]
        tui: bool,
        /// Time between counter reads, in milliseconds
        #[arg(long, default_value_t = 100, conflicts_with = "tui")]
        interval: u64,
        #[command(flatten)]
        elf: Elf,
        #[command(flatten)]
        probe: ProbeOptions,
        #[command(flatten)]
        log: LogOptions,
    },
    /// Reset counters to zero on a connected target
    Reset {
        /// Reset BKP counters as well if they are in use
        #[clap(default_value = "false", long)]
        bkp: bool,
        #[command(flatten)]
        elf: Elf,
        #[command(flatten)]
        check: Check,
        #[command(flatten)]
        probe: ProbeOptions,
    },
    /// Run terminal UI
    Tui {
        #[command(flatten)]
        elf: Elf,
        #[command(flatten)]
        check: Check,
        #[command(flatten)]
        probe: ProbeOptions,
        #[command(flatten)]
        log: LogOptions,
    },
    /// The ELF directory, where the ELF of the firmware a target runs is found by its build id
    #[command(subcommand)]
    Elf(ElfCommand),
}

pub fn process_cmd(cmd: Command, format: Format) -> anyhow::Result<()> {
    match cmd {
        Command::Elf(cmd) => elf_cmd::run(cmd)?,
        Command::List(elf) => {
            let elf_path = elf.resolve()?;
            let counters = Counters::load_elf(&elf_path)?;
            if format == Format::Text {
                cnt_view::list::list(&counters);
            } else {
                output::counters(format, &counters, &elf_path)?;
            }
        }
        Command::Read {
            watch: true,
            interval,
            elf,
            check,
            probe,
            log,
        } => {
            if format == Format::Json {
                bail!("--watch prints a stream of changes, use --format jsonl or text");
            }
            let Attached {
                mut session,
                mut counters,
                elf_path,
            } = attach(&elf, &probe, check.force)?;
            let core = session.core(0)?;
            let defmt = log.reader(&elf_path);
            let mut source = ProbeSource::new(core, &counters, defmt);
            cnt_view::watch(
                &mut counters,
                &mut source,
                format,
                Duration::from_millis(interval),
            )?;
        }
        Command::Run {
            tui,
            interval,
            elf,
            probe,
            log,
        } => {
            if tui && format != Format::Text {
                bail!("The TUI only supports text output");
            }
            if format == Format::Json {
                bail!("run prints a stream of changes, use --format jsonl or text");
            }
            let elf_path = elf.resolve()?;
            let mut counters = Counters::load_elf(&elf_path)?;
            let defmt = log.reader(&elf_path);
            let mut session = probe.attach(Some(&elf_path))?;
            // Runs the firmware just flashed, nothing to check
            run::flash_and_reset(&mut session, &elf_path, defmt.as_ref())?;
            keep_elf(&elf_path);
            let core = session.core(0)?;
            let mut source = ProbeSource::new(core, &counters, defmt);
            if tui {
                cnt_view::tui(&mut counters, &mut source, "")?;
            } else {
                cnt_view::watch(
                    &mut counters,
                    &mut source,
                    format,
                    Duration::from_millis(interval),
                )?;
            }
        }
        Command::Read {
            elf, check, probe, ..
        } => {
            let Attached {
                mut session,
                mut counters,
                elf_path,
            } = attach(&elf, &probe, check.force)?;
            let core = session.core(0)?;
            let mut source = ProbeSource::new(core, &counters, None);
            counters.read(&mut source)?;
            if format == Format::Text {
                cnt_view::print(&counters);
            } else {
                output::counters(format, &counters, &elf_path)?;
            }
        }
        Command::Reset {
            bkp,
            elf,
            check,
            probe,
        } => {
            let Attached {
                mut session,
                counters,
                ..
            } = attach(&elf, &probe, check.force)?;
            let core = session.core(0)?;
            let mut source = ProbeSource::new(core, &counters, None);
            let hint = theme().hint;
            let mut done = vec![];
            for storage in [Storage::Ram, Storage::Bkp] {
                let in_use = match storage {
                    Storage::Ram => counters.ram_counters().is_some(),
                    Storage::Bkp => bkp && counters.bkp_counters().is_some(),
                };
                if !in_use {
                    continue;
                }
                if format == Format::Text {
                    println!("{hint}Resetting {storage} counters{hint:#}");
                }
                counters.reset(storage, &mut source)?;
                done.push(storage);
            }
            if format != Format::Text {
                output::reset(format, &done)?;
            }
        }
        Command::Tui {
            elf,
            check,
            probe,
            log,
        } => {
            if format != Format::Text {
                bail!(
                    "The TUI only supports text output, use `cnt read --format json|jsonl` instead"
                );
            }
            let Attached {
                mut session,
                mut counters,
                elf_path,
            } = attach(&elf, &probe, check.force)?;
            let core = session.core(0)?;
            let defmt = log.reader(&elf_path);
            let mut source = ProbeSource::new(core, &counters, defmt);
            cnt_view::tui(&mut counters, &mut source, "")?;
        }
    }
    Ok(())
}

/// A target attached to, with the ELF to decode its counters.
struct Attached {
    session: probe_rs::Session,
    counters: Counters,
    elf_path: PathBuf,
}

/// Attach to the target and pick the ELF to decode it with: the ELF given or the newest one under `target/`, checked
/// against the target's build id ([`checked`]); without either, the stored ELF with the target's build id
/// ([`target::identify`]).
fn attach(elf: &Elf, probe: &ProbeOptions, force: bool) -> anyhow::Result<Attached> {
    match elf.resolve() {
        Ok(mut elf_path) => {
            let mut counters = Counters::load_elf(&elf_path)?;
            let mut session = probe.attach(Some(&elf_path))?;
            checked(
                &mut session.core(0)?,
                &mut counters,
                &mut elf_path,
                elf.given(),
                force,
            )?;
            Ok(Attached {
                session,
                counters,
                elf_path,
            })
        }
        Err(no_project_elf) => {
            let mut session = probe.attach(None)?;
            let elf_path = target::identify(&mut session.core(0)?)
                .with_context(|| format!("{no_project_elf}"))?;
            let counters = Counters::load_elf(&elf_path)?;
            Ok(Attached {
                session,
                counters,
                elf_path,
            })
        }
    }
}

/// [`target::check_firmware`], switching to the ELF with the target's build id if it found one.
fn checked(
    core: &mut probe_rs::Core,
    counters: &mut Counters,
    elf_path: &mut PathBuf,
    given: bool,
    force: bool,
) -> anyhow::Result<()> {
    if let Some(found) = target::check_firmware(core, counters, elf_path, given, force)? {
        *counters = Counters::load_elf(&found)?;
        *elf_path = found;
    }
    Ok(())
}

/// Store the ELF just flashed by its build id (`cnt_core::elf::add`), so `counters`/`log` can find it by build id
/// later, on this machine or (if a shared directory is configured) another one, without `--elf`. The flash already
/// succeeded, so a failure here (e.g. no cache directory) is a warning, not an error.
fn keep_elf(elf_path: &Path) {
    let Some(dir) = cnt_core::elf::default_write_dir() else {
        return;
    };
    if let Err(e) = cnt_core::elf::add(elf_path, &dir) {
        let warn = theme().warn;
        eprintln!("⚠️ {warn}Could not cache the flashed ELF: {e}{warn:#}");
    }
}
