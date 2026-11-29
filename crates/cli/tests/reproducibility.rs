use std::{path::Path, process::Command};

fn repository_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("cannot resolve repository root")
}

#[test]
fn independent_clean_builds_are_byte_identical_after_normalization() {
    let binary = Path::new(env!("CARGO_BIN_EXE_tsnative"));
    let root = repository_root();
    let output = Command::new(binary)
        .current_dir(&root)
        .arg("repro-check")
        .arg("tests/fixtures/fib_main.ts")
        .output()
        .expect("cannot run tsnative repro-check");
    assert!(
        output.status.success(),
        "repro-check failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("byte-identical"));
    assert!(stdout.contains("build ID disabled"));
    assert!(stdout.contains("/first/"));
    assert!(stdout.contains("/second/"));
}

#[test]
fn doctor_reports_pinned_toolchain_versions() {
    let binary = Path::new(env!("CARGO_BIN_EXE_tsnative"));
    let root = repository_root();
    let output = Command::new(binary)
        .current_dir(&root)
        .arg("doctor")
        .output()
        .expect("cannot run tsnative doctor");
    assert!(
        output.status.success(),
        "doctor failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("rust 1.93.1"));
    assert!(stdout.contains("support 1.0.0"));
}
