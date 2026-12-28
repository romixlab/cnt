# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). All crates in the workspace (`cnt`, `cnt_macro`, `cnt_core`,
`cnt_view`, `cnt_cli`) share one version.

## [Unreleased]

## [0.5.6] - 2026-12-28

### Changed

- `cnt`: a counter out of bounds is ignored instead of a panic (debug assertion in debug builds), which saves flash.
- `cnt`: firmware with counters needs `cnt.x` to link (except with rustc 1.88), instead of panicking when it counts.

## [0.5.5] - 2026-12-12

### Fixed

- `cnt_core`: `ruzstd` 0.9.1 (RUSTSEC-2026-0344) plus a 512 MiB cap on a release archive's decompressed size.

## [0.5.4] - 2026-12-02

### Fixed

- `read`, `tui` and `reset` without an ELF work outside a cargo project: the target's build id picks a stored ELF.

## [0.5.3] - 2026-11-07

- docs: internal references removed

## [0.5.2] - 2026-11-06

### Added

- `examples/b135_demo`: a demo firmware for the B135 board (STM32H725IG, embassy) that shows what `cnt tui` displays.
  A made-up instrument tells a 36 s story: a USB transfer ramps up into megabytes, the CAN bus goes bus-off and
  recovers while the control loop overruns, and a USB bus reset clears the `usb` instance counters. It has `u32` and
  `u64` counters, groups, units (`B`, `µs`, `mAs`), all five severities, `cnt_if!`, a `bkp_cnt!` boot counter in
  the RTC backup registers and defmt logs of its own crate only. 11 KiB of flash, 1.6 KiB of static RAM. `just demo`
  flashes it and opens the TUI.
- `justfile`: `test` (with `--changed`), `test-all` and `lint`, which also checks the demo firmware with clippy.

### Fixed

- `cnt`: builds without warnings on rustc 1.99, where `fetch_update` is deprecated: it stays, as `try_update` is newer
  than the MSRV (1.88).

## [0.5.1] - 2026-10-16

### Added

- `cnt_core::elf`: a config file (`~/.config/ww/config.toml` on Linux, `config_path`), `[elf] dirs` entry
  (`config_dirs`) for directories searched for `<build id>.elf` in addition to `WW_ELF_PATH` and the ELF
  directory, e.g. one kept in sync between machines (Syncthing or similar) so a board flashed on one machine is
  found by `cnt`/`ww`/a WireWeaver host app on another without anyone exporting an environment variable.
  `default_write_dir` picks the first configured directory over the ELF directory, so `add` (`cnt elf add`, and
  `cnt run`'s own call below) publishes straight into the shared directory when one is configured.
- `cnt run` (the cargo runner) now caches the ELF it just flashed by build id (`cnt_core::elf::add`), so
  `counters`/`log` find it later without `--elf`, on this machine or (with a configured shared directory) another
  one. A failure to cache (e.g. no cache directory) is a warning, not a reason to fail a flash that already
  succeeded.

## [0.5.0] - 2026-10-15

### Added

- `cnt`: `ram_used_words()` and `bkp_used_words()`, the words of each buffer taken by counters (fixed at link time
  in firmware, from `__RAM_COUNTERS_MARKER_END` / `__BKP_COUNTERS_MARKER_END`), and `SIGNATURE_VERSION`, the format
  version in `_CNT_SIGNATURE`. Firmware serving its counters over another path than a probe (`ww_counters`) reports
  them. With the `disabled` feature these are 0 and `counters_ram_buffer()` / `counters_bkp_buffer()` are empty, so
  such code compiles either way.
- `cnt_core`: `Source`, where buffer words come from (a probe, a WireWeaver device, a test), with
  `Counters::read`, `Counters::read_changes` (every counter as `Event::Initial` first, then `Change` / `Reset` /
  `Decrease`, moved here from the CLI) and `Counters::reset`. Reads cover only the words in use
  (`CountersBlock::used_words`), and a `u64` counter whose high word changed or whose value went down is read again
  until its high word reads the same twice, so a carry between the two words no longer shows a torn value.
- `cnt_core`: `elf` module, the firmware ELF by GNU build id: `Counters::build_id()` and `build_id_note()` (where
  the note is in flash), `parse_build_id_note`, `resolve` (an ELF given explicitly is checked, else `<build id>.elf`
  in `WW_ELF_PATH` and the ELF directory `~/.cache/ww/elf`, else the binaries under `target/`), `add` (an ELF or a
  release ELF archive, `.tar.zst` or `.tar`, into the ELF directory by build id), `target_binaries`.
- `cnt_core`: `Counters::from_elf(bytes)`, `Log` (a firmware log message for the views), `CountersBlock::value`,
  `capacity_words`.
- `cnt_view`: new crate with the terminal views of the CLI (list, read, `read --watch`, the TUI, JSON output, theme)
  over any `Source`, so `ww counters` shows the same over WireWeaver. `tui::draw_once` draws one frame on any
  ratatui terminal (embedding, tests with `TestBackend`).
- `cnt_cli`: `read`, `tui` and `reset` read the build id note from the target's flash and refuse an ELF of other
  firmware (`--force` to use it anyway). Without an ELF argument, the ELF with the target's build id is used if
  `target/`, `WW_ELF_PATH` or `~/.cache/ww/elf` has it.
- `cnt_cli`: `cnt elf add <ELF or archive>...` puts ELFs into the ELF directory by build id, `cnt elf id <ELF>`
  prints one's build id.
- `cnt_cli`: `--version` shows the git SHA and build time.
- `fixtures/counters_fw`: a test firmware (Cortex-M, build id in flash) whose ELF the host tests decode,
  `just fixtures` rebuilds `cnt_core/tests/fixtures/counters_fw.elf`.

### Changed

- `justfile` gets a `default` recipe (`@just --list`), so a bare `just` only lists the recipes instead of
  running `install-local`.

### Changed

- `cnt_core`: ⚠️ `CountersBlock::read_values(&[u8])` is replaced by `set_words(&[u32])`, which takes the words from
  the start of the buffer up to `used_words()` (not the whole buffer).

## [0.4.1] - 2026-10-03

### Added

- `cnt_cli`: `--format json|jsonl` (or `CNT_FORMAT`) for `list`, `read` and `reset`, for use from scripts, CI and
  agents. `json` prints one document with a list of blocks (storage, address, size, used and free bytes, counters),
  `jsonl` one object per counter with its `storage`. Counters have a `value` when read from a target.
- `cnt_cli`: `read --watch [--interval <MS>]` polls the target and prints counters whose value changed, with their
  current value. In `jsonl` lines carry `event` (`initial`/`change`, `reset` when all non-zero counters of a buffer
  decreased, `decrease` when only some did) and `ts` (Unix milliseconds).
- `cnt_cli`: defmt logs. `read --watch` and the TUI decode defmt-rtt logs of the firmware and show them together with
  the counters, over the same probe session (`--no-defmt` to disable). The defmt channel is set to blocking while
  attached and restored on exit, Ctrl+C included. In `jsonl` logs are `{"event": "log", ...}` lines.
- `cnt_cli`: `cnt run [--tui]` flashes the firmware, resets the target and shows logs and counter changes, so it can
  replace `probe-rs run` as the cargo runner. `--chip` is also taken from a `cnt run --chip <CHIP>` runner. Flashing
  shows a progress bar per operation (erase, program, verify) on a terminal.
- `cnt_cli`: `q` (or Esc) stops `read --watch` and `cnt run` when stdin is a terminal, like Ctrl+C.
- `cnt_core`: `Storage`, `Ty` and `Severity` implement `Serialize`.
- `cnt`: `Counters::get(event)` reads a counter and `Counters::clear()` sets all counters of an instance to 0, so that
  firmware and tests running on the target (e.g. with embedded-test, where probe-rs holds the probe) can check counter
  values. u64 counters are read without tearing unless the read preempts an increment of the same counter.

### Fixed

- `cnt` depends on the exact `cnt_macro` version, as the generated code uses items new in `cnt` 0.4.1. `cnt` 0.4.0
  together with `cnt_macro` 0.4.1 does not compile.
- Host builds (any `target_os` other than `none`, e.g. unit tests of a firmware or driver crate) no longer panic with
  an out of bounds index on the first count. Without `cnt.x` counter words are now allocated from the buffer on first
  use, so counters work and can be read with `counters_ram_buffer`/`counters_bkp_buffer`. Both buffers default to
  6400 words on a host, enough for tests running in parallel to each use their own `Counters` statics, as the README
  now recommends. Doc examples run instead of being `no_run`.

## [0.4.0] - 2026-09-29

### Breaking changes

- Counter format version 2: `cnt_cli` 0.4 requires firmware built with `cnt` 0.4, and vice versa.
- Locations come from the macro call site (`proc_macro::Span::file`/`line`, Rust 1.88+) instead of DWARF: `cnt_core`
  no longer depends on `gimli`, `Location` is `{ file: Arc<String>, line }` (the compiler's view of the path, e.g.
  relative to the workspace), there is no module path and no `<unknown location>`.
- `cnt_core`: `Counter::buf` replaced by `idx` (word index) and `addr`; `Ty::len()` (bytes) replaced by `bytes()` and
  `words()`; `Storage::RAM`/`BKP` renamed to `Ram`/`Bkp`; `Counter::location` is not optional; `Counter::layout` and
  `Counter::qualified_name()` added; `CountersBlock::used_bytes()` and `Counters::blocks()` added.
- Marker symbol names are JSON objects with a `kind` member, `storage` is `ram`/`bkp`, `crate_name` renamed to `crate`.

### Added

- `cnt!` and `bkp_cnt!` count unconditionally, without a `true` argument: `cnt!(packet_count: u32)`.
- Instance counters: `#[derive(cnt::Count)]` on an enum with `#[count(u64, unit = "B", warn)]` variant attributes,
  `cnt::counters!(Type, name)`/`cnt::bkp_counters!(Type, name)` in a `static`, and `Counters<E>::count`, `count_if`,
  `add`. A library taking `&'static Counters<E>` gets separate counters per instance, named by the firmware.
- On cores with `target_has_atomic = "32"` (Cortex-M3 and up) counters are updated with `fetch_add`/`fetch_update`,
  so an update preempted by an interrupt updating the same counter is retried instead of lost. Cores without (thumbv6m)
  keep the plain load-add-store.
- `disabled` feature of `cnt`: macros expand to nothing, `Counters<E>` is a zero-sized no-op, no buffers or marker
  sections are emitted and `cnt.x` is empty. `cnt::DISABLED` constant.
- Counter markers are `#[used]`, a `cnt_if!` whose condition is optimized out still appears in host tools.
- `cnt_cli` shows counters as `group/name` and instance counters as `instance/Variant`, with the crate and `Count` type
  in the location line.

### Fixed

- The disambiguator of otherwise identical invocations includes the call site's file, line and column, instead of
  relying solely on the unstable `Debug` output of `Span`.

## [0.3.0] - 2026-09-29

### Breaking changes

- `cnt::counters_ram_buffer()` and `cnt::counters_bkp_buffer()` return `&'static [AtomicU32]` instead of
  `&'static [u32]`. Read values with `word.load(Ordering::Relaxed)`. A shared slice of plain `u32` over memory that
  interrupts keep writing to was undefined behaviour.
- `cnt.x` is now generated by the `cnt` build script and asserts at link time that all counters fit into the buffers.
  Firmware with too many counters fails to link with `cnt: too many RAM counters ...` instead of corrupting memory or
  panicking at runtime.
- `bkp_cnt_if!` requires a `BKPSRAM` memory region in `memory.x` (or `CNT_BKP_MEMORY_REGION` set to an existing
  region) when `CNT_BKP_BUFFER_SIZE_WORDS` is non-zero. Previously the BKP buffer silently ended up in `.bss` and was
  zeroed on every reset.
- `cnt_cli` reports an error instead of panicking when the counters in an ELF do not fit into the buffer.

### Added

- `+= <expr>` is optional in `cnt_if!`/`bkp_cnt_if!`, `cnt_if!(true, packet_count: u32)` counts by 1.
- Trailing commas are accepted in the macros, leftover tokens are reported instead of ignored.
- `_CNT_SIGNATURE` contains a magic and a format version, checked by `cnt_cli`. Firmware built with 0.2.0 (all-zero
  signature) is still accepted.
- `cnt_cli` verifies that the `.counters_ram`/`.counters_bkp` sections are placed at address 0 by the linker script.
- `cnt_cli`: probe and target selection like the probe-rs CLI (`--probe`, `--protocol`, `--speed`,
  `--connect-under-reset`, `--chip-description-path`, `PROBE_RS_*` environment variables), interactive probe selection
  when several are connected.
- `cnt_cli`: `--chip` is taken from a `probe-rs run --chip <CHIP>` runner in `.cargo/config.toml` when omitted.
- `cnt_cli`: the ELF path can be omitted inside a cargo project, the most recently built binary is used.
- `cnt_cli`: `--version`, styled help, shared colour theme for the CLI and TUI with a 16-colour fallback.
- TUI shows BKP counters in a second table, defmt-style locations relative to the current directory, severity icons,
  and highlights recently changed values. `r` resets RAM counters, `R` BKP counters.
- Documentation: non-volatile counters setup, limitations of lock-free counting when one call site runs in several
  contexts, that the dependency must be named `cnt`.

### Fixed

- Soundness: counter updates no longer create `&mut` references to the buffers, so an interrupt updating one counter
  while another update is in progress is not undefined behaviour. u64 counters are accessed as two aligned u32 words
  instead of through an unaligned `*mut u64`.
- Soundness: the u64 increment functions used unchecked pointer arithmetic; an out-of-bounds counter index wrote past
  the buffer. They now panic like the u32 ones (and cannot be reached with the linker script asserts).
- Macro hygiene: the generated code introduced a local `counter_idx`, shadowing a user variable of the same name used
  in the `+=` expression. The generated code refers to `::cnt` explicitly.
- The unknown-severity error points at the severity token instead of the type.
- `_CNT_SIGNATURE` was a `static mut` in `.rodata`, producing a `LOAD segment with RWX permissions` linker warning.
- Location lookup is best-effort: a compilation unit without a line program or an odd DWARF entry no longer fails
  loading the whole ELF, the affected counter is listed with `<unknown location>`.
- `cnt_cli` no longer aborts when DWARF variable names or a `FileIndex` are unusual.
- README: `Cargo.toml` typo, `as u32` missing in the expression example.

## [0.2.0] - 2026-09-06

### Added

- `_CNT_SIGNATURE` static, reserved for identifying the counters format.
- TUI demo and expanded README.

### Fixed

- macOS host builds (section names).

### Changed

- Workspace-level dependency versions.

## [0.1.0] - 2026-07-19

Initial release, extracted from `embedded_bedrock`.

### Added

- `cnt_if!` and `bkp_cnt_if!` macros for `u32` and `u64` counters in a RAM or non-volatile buffer, with an optional
  `+= <expr>` amount, unit, severity (`error`, `warn`, `info`, `debug`, `trace`) and group.
- Unique counter indices assigned by the linker via the `cnt.x` linker script, buffer sizes configurable with
  `CNT_RAM_BUFFER_SIZE_WORDS` and `CNT_BKP_BUFFER_SIZE_WORDS`.
- `counters_ram_buffer()` and `counters_bkp_buffer()` for sending counters from the firmware.
- `cnt_core`: ELF parsing of counter symbols and DWARF locations (based on defmt).
- `cnt_cli`: `list`, `read`, `reset` and a ratatui-based `tui` reading counters from a target with probe-rs,
  human-readable byte values.

[Unreleased]: https://github.com/romixlab/cnt/compare/v0.4.1...HEAD
[0.4.1]: https://github.com/romixlab/cnt/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/romixlab/cnt/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/romixlab/cnt/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/romixlab/cnt/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/romixlab/cnt/releases/tag/v0.1.0
