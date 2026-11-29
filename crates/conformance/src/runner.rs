use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

use crate::{eval::evaluate_program, fixture::Fixture, format::canonical_number};

#[derive(Debug, Clone)]
pub struct Outcome {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

#[derive(Debug, Clone)]
pub struct ImplementationOutcome {
    pub implementation: &'static str,
    pub outcome: Outcome,
}

pub struct SuiteRunner {
    tsnative: PathBuf,
    go_runner: PathBuf,
    typescript_runner: PathBuf,
    work_root: PathBuf,
}

static COUNTER: AtomicUsize = AtomicUsize::new(0);

impl SuiteRunner {
    pub fn new(tsnative: &Path) -> Result<Self, String> {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .map_err(|error| format!("cannot resolve repository root: {error}"))?;
        let conformance_root = repo_root.join("target/conformance");
        fs::create_dir_all(&conformance_root)
            .map_err(|error| format!("cannot create {}: {error}", conformance_root.display()))?;
        let go_runner = conformance_root.join("tsnative-go-reference");
        let go_module = repo_root.join("tests/conformance/go");
        let status = Command::new("go")
            .current_dir(&go_module)
            .arg("build")
            .arg("-o")
            .arg(&go_runner)
            .arg(".")
            .status()
            .map_err(|error| format!("cannot start go: {error}"))?;
        if !status.success() {
            return Err("go build failed for the conformance reference runner".to_owned());
        }
        let typescript_runner = conformance_root.join("typescript/main.js");
        if let Some(parent) = typescript_runner.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        let typescript_module = repo_root.join("tests/conformance/typescript");
        for arguments in [
            &["ci"][..],
            &["run", "typecheck"][..],
            &["run", "build"][..],
        ] {
            let status = Command::new("npm")
                .current_dir(&typescript_module)
                .args(arguments)
                .status()
                .map_err(|error| format!("cannot start npm: {error}"))?;
            if !status.success() {
                return Err(format!(
                    "npm {} failed for the TypeScript reference runner",
                    arguments.join(" ")
                ));
            }
        }
        Ok(Self {
            tsnative: tsnative.to_path_buf(),
            go_runner,
            typescript_runner,
            work_root: conformance_root.join("cases"),
        })
    }

    pub fn check_fixture(&self, fixture: &Fixture) -> Result<(), String> {
        let report = self.run_fixture(fixture)?;
        let mut failures = Vec::new();
        for implementation in &report.outcomes {
            let outcome = &implementation.outcome;
            if outcome.stdout != fixture.expected_stdout
                || outcome.exit_code != fixture.expected_exit_code
            {
                failures.push(format!(
                    "  {}: expected stdout {:?} and exit {}, got stdout {:?} and exit {}; stderr {:?}",
                    implementation.implementation,
                    fixture.expected_stdout,
                    fixture.expected_exit_code,
                    outcome.stdout,
                    outcome.exit_code,
                    outcome.stderr
                ));
            }
        }
        if failures.is_empty() {
            remove_dir_if_exists(&report.work_dir)?;
            Ok(())
        } else {
            Err(format!(
                "fixture {} failed:\n{}\nartifacts preserved in {}",
                fixture.name,
                failures.join("\n"),
                report.work_dir.display()
            ))
        }
    }

    pub fn check_program(
        &self,
        name: &str,
        source: &str,
        expected_stdout: &str,
        expected_exit_code: i32,
    ) -> Result<(), String> {
        self.check_fixture(&Fixture::from_parts(
            name.to_owned(),
            source.to_owned(),
            expected_stdout.to_owned(),
            expected_exit_code,
            Vec::new(),
        ))
    }

    fn run_fixture(&self, fixture: &Fixture) -> Result<Report, String> {
        let safe_name = safe_name(&fixture.name);
        let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
        let work_dir = self
            .work_root
            .join(format!("{safe_name}-{}-{sequence}", std::process::id()));
        remove_dir_if_exists(&work_dir)?;
        fs::create_dir_all(&work_dir)
            .map_err(|error| format!("cannot create {}: {error}", work_dir.display()))?;

        let fixture_path = work_dir.join(format!("{safe_name}.fixture.ts"));
        let program_path = work_dir.join(format!("{safe_name}.ts"));
        fs::write(&fixture_path, fixture.document())
            .map_err(|error| format!("cannot write {}: {error}", fixture_path.display()))?;
        fs::write(&program_path, &fixture.source)
            .map_err(|error| format!("cannot write {}: {error}", program_path.display()))?;

        let mut outcomes = vec![ImplementationOutcome {
            implementation: "rust",
            outcome: rust_outcome(&fixture.source),
        }];
        outcomes.push(ImplementationOutcome {
            implementation: "typescript",
            outcome: command_outcome(
                Command::new("node")
                    .current_dir(&work_dir)
                    .arg(&self.typescript_runner)
                    .arg(&fixture_path),
            )?,
        });
        outcomes.push(ImplementationOutcome {
            implementation: "go",
            outcome: command_outcome(
                Command::new(&self.go_runner)
                    .current_dir(&work_dir)
                    .arg(&fixture_path),
            )?,
        });
        outcomes.push(ImplementationOutcome {
            implementation: "native",
            outcome: command_outcome(
                Command::new(&self.tsnative)
                    .current_dir(&work_dir)
                    .arg("run")
                    .arg(&program_path),
            )?,
        });

        Ok(Report { outcomes, work_dir })
    }
}

struct Report {
    outcomes: Vec<ImplementationOutcome>,
    work_dir: PathBuf,
}

fn rust_outcome(source: &str) -> Outcome {
    match evaluate_program(source) {
        Ok(value) => Outcome {
            stdout: format!("{}\n", canonical_number(value)),
            stderr: String::new(),
            exit_code: 0,
        },
        Err(error) => Outcome {
            stdout: String::new(),
            stderr: error.to_string(),
            exit_code: 1,
        },
    }
}

fn command_outcome(command: &mut Command) -> Result<Outcome, String> {
    let output = command.output().map_err(|error| {
        format!(
            "cannot start {}: {error}",
            command.get_program().to_string_lossy()
        )
    })?;
    Ok(Outcome {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        exit_code: output.status.code().unwrap_or(1),
    })
}

fn safe_name(name: &str) -> String {
    let value = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .take(64)
        .collect::<String>();
    if value.is_empty() {
        "fixture".to_owned()
    } else {
        value
    }
}

fn remove_dir_if_exists(path: &Path) -> Result<(), String> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot clean {}: {error}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::safe_name;

    #[test]
    fn sanitizes_fixture_names() {
        assert_eq!(safe_name("fib/10"), "fib_10");
        assert_eq!(safe_name(""), "fixture");
    }
}
