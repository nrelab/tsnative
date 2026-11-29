use std::{env, fs, path::Path, process::ExitCode};

use tsnative_conformance::{canonical_number, evaluate_program, fixture::parse_document};

fn main() -> ExitCode {
    let mut arguments = env::args().skip(1);
    let Some(path) = arguments.next() else {
        eprintln!("usage: tsnative-conformance-rust <fixture.ts>");
        return ExitCode::from(2);
    };
    if arguments.next().is_some() {
        eprintln!("error: too many arguments");
        return ExitCode::from(2);
    }
    let document = match fs::read_to_string(&path) {
        Ok(document) => document,
        Err(error) => {
            eprintln!("error: cannot read {path}: {error}");
            return ExitCode::from(1);
        }
    };
    let fixture = match parse_document(Path::new(&path), &document) {
        Ok(fixture) => fixture,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(1);
        }
    };
    match evaluate_program(&fixture.source) {
        Ok(value) => {
            print!("{}", canonical_number(value));
            println!();
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}
