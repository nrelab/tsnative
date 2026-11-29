use std::path::Path;

use tsnative_conformance::{SuiteRunner, load_fixtures};

#[test]
fn implementations_agree_on_canonical_fixtures() {
    let binary = Path::new(env!("CARGO_BIN_EXE_tsnative"));
    let runner = SuiteRunner::new(binary).expect("cannot initialize the conformance runner");
    let fixtures_directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance/fixtures");
    let mut fixtures =
        load_fixtures(&fixtures_directory).expect("cannot load conformance fixtures");
    let regressions_directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance/regressions");
    if regressions_directory.is_dir() {
        fixtures.extend(
            load_fixtures(&regressions_directory).expect("cannot load regression fixtures"),
        );
    }
    assert!(!fixtures.is_empty(), "no conformance fixtures were found");

    let mut failures = Vec::new();
    for fixture in &fixtures {
        if let Err(error) = runner.check_fixture(fixture) {
            failures.push(error);
        }
    }
    assert!(
        failures.is_empty(),
        "cross-language conformance failures:\n{}",
        failures.join("\n")
    );
}
