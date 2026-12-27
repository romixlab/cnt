//! Firmware with counters links with the `cnt.x` linker script only. Not so with rustc 1.88, see
//! `require_linker_script` in `cnt_macro`.
#![cfg(not(feature = "disabled"))]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

const TARGET: &str = "thumbv7em-none-eabihf";

const COUNTERS: &str = "
    cnt::cnt!(loops: u32);
    cnt::cnt!(bytes: u64 += 5);
";
const INSTANCE: &str = "
    #[derive(cnt::Count)]
    enum Event { Loop }
    static CNT: cnt::Counters<Event> = cnt::counters!(Event, x);
    CNT.count(Event::Loop);
";
/// Uses the crate, e.g. through a library with optional counters, but has none.
const NO_COUNTERS: &str = "
    #[derive(cnt::Count)]
    enum Event { Loop }
    fn feed(counters: Option<&'static cnt::Counters<Event>>) {
        if let Some(counters) = counters {
            counters.count(Event::Loop);
        }
    }
    feed(None);
";

/// `BODY` is replaced with one of the above. None has a warning, so that this also builds where warnings are denied.
const MAIN: &str = r#"
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
extern "C" fn _start() -> ! {
    loop {
        BODY
    }
}
"#;

/// Whether the standard library of `TARGET` is installed.
fn has_target() -> bool {
    let output = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(["--print", "target-libdir", "--target", TARGET])
        .output()
        .expect("rustc runs");
    output.status.success() && Path::new(String::from_utf8_lossy(&output.stdout).trim()).is_dir()
}

/// Creates a package with the firmware, locked to the dependency versions of the workspace.
fn firmware() -> PathBuf {
    let cnt = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("link_firmware");
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"link_firmware\"\nedition = \"2024\"\n\n[workspace]\n\n\
             [dependencies]\ncnt = {{ path = {cnt:?} }}\n"
        ),
    )
    .unwrap();
    let lock = cnt.join("../Cargo.lock");
    if lock.exists() {
        fs::copy(lock, dir.join("Cargo.lock")).unwrap();
    }
    dir
}

/// Builds the firmware with `body` in release mode, returns whether that worked and what cargo printed.
fn build(dir: &Path, body: &str, link_args: &str) -> (bool, String) {
    fs::write(dir.join("src/main.rs"), MAIN.replace("BODY", body)).unwrap();
    let output = Command::new(env!("CARGO"))
        .current_dir(dir)
        .args(["build", "--release", "--target", TARGET, "--target-dir"])
        .arg(dir.join("target"))
        .env("RUSTFLAGS", link_args)
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .expect("cargo runs");
    let log = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.success(), log)
}

#[test]
fn firmware_links_with_cnt_x_only() {
    if !has_target() {
        println!("skipped: {TARGET} missing");
        return;
    }
    let dir = firmware();

    for body in [COUNTERS, INSTANCE] {
        let (ok, log) = build(&dir, body, "-Clink-arg=-Tcnt.x");
        assert!(ok, "`{body}` does not link with cnt.x:\n{log}");

        let (ok, log) = build(&dir, body, "");
        assert!(!ok, "`{body}` links without cnt.x");
        assert!(
            log.contains("undefined symbol: __cnt_x_missing_add_link_arg_Tcnt_x"),
            "`{body}` fails for another reason than a missing cnt.x:\n{log}"
        );
    }

    let (ok, log) = build(&dir, NO_COUNTERS, "");
    assert!(ok, "needs cnt.x without having counters:\n{log}");
}
