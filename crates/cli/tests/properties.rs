use std::{fs, path::Path};

use tsnative_conformance::{Fixture, SuiteRunner};

const SEED: u64 = 0x5453_4E41_564D_355F;
const CASE_COUNT: usize = 32;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    fn range(&mut self, low: u64, high: u64) -> u64 {
        low + self.next() % (high - low + 1)
    }
}

fn fibonacci(n: u64) -> i64 {
    let mut previous = 0;
    let mut current = 1;
    for _ in 0..n {
        let next = previous + current;
        previous = current;
        current = next;
    }
    previous
}

fn generate_cases() -> Vec<(String, String, i64)> {
    let mut random = Rng(SEED);
    let mut cases = Vec::with_capacity(CASE_COUNT);
    for index in 0..CASE_COUNT {
        let (name, source, expected) = match index % 5 {
            0 => {
                let a = random.range(1, 15);
                let b = random.range(1, 9);
                let c = random.range(1, 6);
                let d = random.range(1, 12);
                let expected = a as i64 + (b * c) as i64 - d as i64;
                (
                    format!("property-{index:02}-arithmetic"),
                    format!("function main(): number {{\n    return {a} + {b} * {c} - {d};\n}}\n"),
                    expected,
                )
            }
            1 => {
                let a = random.range(2, 12);
                let b = random.range(1, 9);
                let c = random.range(1, 20);
                let expected = (a * b) as i64 - c as i64;
                (
                    format!("property-{index:02}-multiply"),
                    format!("function main(): number {{\n    return {a} * {b} - {c};\n}}\n"),
                    expected,
                )
            }
            2 => {
                let divisor = random.range(1, 6);
                let quotient = random.range(0, 20);
                let dividend = divisor * quotient;
                (
                    format!("property-{index:02}-divide"),
                    format!("function main(): number {{\n    return {dividend} / {divisor};\n}}\n"),
                    quotient as i64,
                )
            }
            3 => {
                let value = random.range(0, 10);
                let pivot = random.range(1, 9);
                let then_value = random.range(1, 20);
                let else_value = random.range(21, 40);
                let expected = if value < pivot {
                    then_value as i64
                } else {
                    else_value as i64
                };
                (
                    format!("property-{index:02}-branch"),
                    format!(
                        "function branch(n: number): number {{\n    if (n < {pivot}) {{\n        return {then_value};\n    }}\n    return {else_value};\n}}\n\nfunction main(): number {{\n    return branch({value});\n}}\n"
                    ),
                    expected,
                )
            }
            _ => {
                let argument = random.range(0, 10);
                (
                    format!("property-{index:02}-recursion"),
                    format!(
                        "function fib(n: number): number {{\n    if (n < 2) {{\n        return n;\n    }}\n    return fib(n - 1) + fib(n - 2);\n}}\n\nfunction main(): number {{\n    return fib({argument});\n}}\n"
                    ),
                    fibonacci(argument),
                )
            }
        };
        cases.push((name, source, expected));
    }
    cases
}

#[test]
fn generated_programs_agree_across_implementations() {
    let binary = Path::new(env!("CARGO_BIN_EXE_tsnative"));
    let runner = SuiteRunner::new(binary).expect("cannot initialize the conformance runner");
    let regression_directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance/regressions");
    let mut failures = Vec::new();

    for (name, source, expected) in generate_cases() {
        let expected_stdout = format!("{expected}\n");
        if let Err(error) = runner.check_program(&name, &source, &expected_stdout, 0) {
            let fixture = Fixture::from_parts(
                name.clone(),
                source.clone(),
                expected_stdout,
                0,
                vec!["property".to_owned(), format!("seed-{SEED:x}")],
            );
            if let Err(write_error) = fs::create_dir_all(&regression_directory) {
                failures.push(format!(
                    "case {name} failed and regression directory could not be created: {write_error}\n{error}"
                ));
                continue;
            }
            let regression_path = regression_directory.join(format!("{name}.ts"));
            if let Err(write_error) = fs::write(&regression_path, fixture.document()) {
                failures.push(format!(
                    "case {name} failed and regression fixture could not be written: {write_error}\n{error}"
                ));
            } else {
                failures.push(format!(
                    "case {name} failed; preserved as {}:\n{error}",
                    regression_path.display()
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "property failures with seed {SEED:#018x}:\n{}",
        failures.join("\n")
    );
}
