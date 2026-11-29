use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use ts_native_driver::Target;
use tsnative_codegen::emit_for_target;
use tsnative_mir::{Program, lower, verify};
use tsnative_syntax::parse;
use tsnative_typecheck::check;

const SUPPORT_VERSION_FILE: &str = include_str!("../../../tsnative-support/VERSION");
const DEFAULT_CLANG_VERSION: &str = "15.0.7";
const DEFAULT_LLD_VERSION: &str = "15.0.7";

fn clang_command() -> String {
    env::var("TSNATIVE_CLANG").unwrap_or_else(|_| "clang".to_owned())
}

fn linker_name(target: &Target) -> Option<String> {
    match env::var("TSNATIVE_LINKER") {
        Ok(name) if name.is_empty() => None,
        Ok(name) => Some(name),
        Err(_) => target.uses_lld().then(|| "lld".to_owned()),
    }
}

fn build_id_arguments(target: &Target) -> &'static [&'static str] {
    if target.triple().contains("-apple-") {
        &["-Wl,-no_uuid"]
    } else {
        &["-Wl,--build-id=none"]
    }
}

fn read_pinned_rust_channel() -> Result<String, String> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let toolchain_file = manifest_dir.join("../../rust-toolchain.toml");
    let contents = fs::read_to_string(&toolchain_file)
        .map_err(|error| format!("cannot read {}: {error}", toolchain_file.display()))?;
    contents
        .lines()
        .find_map(|line| {
            let value = line
                .trim()
                .strip_prefix("channel")?
                .trim()
                .strip_prefix('=')?;
            let value = value.trim();
            let first = value.strip_prefix('"')?;
            first.split('"').next().map(str::to_owned)
        })
        .ok_or_else(|| format!("no channel found in {}", toolchain_file.display()))
}

fn tool_version(tool: &str, arguments: &[&str]) -> Result<String, String> {
    let output = Command::new(tool)
        .args(arguments)
        .output()
        .map_err(|error| format!("{tool} is unavailable: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{tool} exited unsuccessfully: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("unknown version")
        .to_owned())
}

fn expect_version(label: &str, version: &str, expected: &str) -> Result<(), String> {
    if version.contains(expected) {
        Ok(())
    } else {
        Err(format!(
            "{label} is pinned to {expected} but reported {version:?}"
        ))
    }
}

fn print_usage() {
    eprintln!(
        "usage: tsnative <doctor|check|build|run|repro-check|emit-ir> [file.ts] [--target <triple>] [-o <path>]"
    );
}

fn run_doctor() -> ExitCode {
    let mut failed = false;
    let host = Target::host();
    println!("tsnative doctor");
    println!("host target: {}", host.triple());
    if Target::parse(host.triple()).is_err() {
        failed = true;
        eprintln!("error: host target is not a supported target triple");
    }

    let rust_channel = match read_pinned_rust_channel() {
        Ok(channel) => channel,
        Err(error) => {
            failed = true;
            eprintln!("error: {error}");
            String::new()
        }
    };
    let checks = [("rustc", "rustc", "--version", rust_channel.as_str())];
    for (label, tool, flag, expected) in checks {
        if expected.is_empty() {
            continue;
        }
        match tool_version(tool, &[flag]) {
            Ok(version) => match expect_version(label, &version, expected) {
                Ok(()) => println!("ok: {label} {version}"),
                Err(error) => {
                    failed = true;
                    eprintln!("error: {error}");
                }
            },
            Err(error) => {
                failed = true;
                eprintln!("error: {error}");
            }
        }
    }

    let clang = clang_command();
    let clang_expected = env::var("TSNATIVE_EXPECTED_CLANG_VERSION")
        .unwrap_or_else(|_| DEFAULT_CLANG_VERSION.to_owned());
    match tool_version(&clang, &["--version"]) {
        Ok(version) => match expect_version("clang", &version, &clang_expected) {
            Ok(()) => println!("ok: clang {version}"),
            Err(error) => {
                failed = true;
                eprintln!("error: {error}");
            }
        },
        Err(error) => {
            failed = true;
            eprintln!("error: {error}");
        }
    }

    if let Some(linker) = linker_name(&host) {
        let linker_tool = format!("ld.{linker}");
        let linker_expected = env::var("TSNATIVE_EXPECTED_LLD_VERSION")
            .unwrap_or_else(|_| DEFAULT_LLD_VERSION.to_owned());
        match tool_version(&linker_tool, &["--version"]) {
            Ok(version) => match expect_version("lld", &version, &linker_expected) {
                Ok(()) => println!("ok: lld {version}"),
                Err(error) => {
                    failed = true;
                    eprintln!("error: {error}");
                }
            },
            Err(error) => {
                failed = true;
                eprintln!("error: {error}");
            }
        }
    }

    let support_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tsnative-support");
    let support = support_dir.join("core/main.c");
    let support_header = support_dir.join("core/runtime.h");
    for path in [&support, &support_header] {
        if path.is_file() {
            println!("ok: support file {}", path.display());
        } else {
            failed = true;
            eprintln!("error: support file is missing: {}", path.display());
        }
    }
    let support_version = SUPPORT_VERSION_FILE.trim();
    println!("ok: tsnative-support {support_version}");

    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let toolchain_file = manifest_dir.join("../../rust-toolchain.toml");
    let llvm_expected = env::var("TSNATIVE_EXPECTED_CLANG_VERSION")
        .unwrap_or_else(|_| DEFAULT_CLANG_VERSION.to_owned());
    println!(
        "pinned: rust {}, clang/LLVM {}, lld {}, support {}",
        rust_channel,
        llvm_expected,
        env::var("TSNATIVE_EXPECTED_LLD_VERSION")
            .unwrap_or_else(|_| DEFAULT_LLD_VERSION.to_owned()),
        support_version
    );
    println!("pinned toolchain file: {}", toolchain_file.display());
    let header_contents = fs::read_to_string(&support_header).unwrap_or_default();
    if !header_contents.contains(&format!("TSNATIVE_SUPPORT_VERSION \"{support_version}\"")) {
        failed = true;
        eprintln!("error: runtime.h does not declare support version {support_version}");
    }

    if failed {
        eprintln!("doctor: failed; install the pinned toolchains and retry");
        ExitCode::from(1)
    } else {
        println!("doctor: ok");
        ExitCode::SUCCESS
    }
}

fn compile_source(source: &str) -> Result<Program, String> {
    let program = parse(source).map_err(|error| error.to_string())?;
    let typed_program = check(&program).map_err(|error| error.to_string())?;
    let mir_program = lower(&typed_program).map_err(|error| error.to_string())?;
    verify(&mir_program).map_err(|error| error.to_string())?;
    Ok(mir_program)
}

fn build_native(
    source_path: &str,
    target: &Target,
    output: Option<&Path>,
) -> Result<PathBuf, String> {
    build_native_in_dir(source_path, target, Path::new("target"), output)
}

fn build_native_in_dir(
    source_path: &str,
    target: &Target,
    output_dir: &Path,
    output: Option<&Path>,
) -> Result<PathBuf, String> {
    if target.triple() != Target::host().triple() {
        return Err(format!(
            "native build currently supports only {}",
            Target::host().triple()
        ));
    }
    let source = fs::read_to_string(source_path)
        .map_err(|error| format!("cannot read {source_path}: {error}"))?;
    let mir_program = compile_source(&source)?;
    let Some(entry) = mir_program
        .functions
        .iter()
        .find(|function| function.name == "main")
    else {
        return Err("native build requires a function main(): number".to_owned());
    };
    if !entry.parameters.is_empty() || entry.return_type != ts_native_hir::Type::Number {
        return Err("native build requires a function main(): number".to_owned());
    }
    let llvm =
        emit_for_target(&mir_program, Some(target.triple())).map_err(|error| error.to_string())?;
    let source_name = Path::new(source_path)
        .file_stem()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "source path has no valid file name".to_owned())?;
    fs::create_dir_all(output_dir)
        .map_err(|error| format!("cannot create target directory: {error}"))?;
    let ir_path = output_dir.join(format!("{source_name}.ll"));
    let executable = output
        .map(PathBuf::from)
        .unwrap_or_else(|| output_dir.join(source_name));
    if let Some(parent) = executable.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create output directory: {error}"))?;
        }
    }
    fs::write(&ir_path, llvm)
        .map_err(|error| format!("cannot write {}: {error}", ir_path.display()))?;
    let support = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tsnative-support/core/main.c");
    let mut command = Command::new(clang_command());
    command
        .arg("-x")
        .arg("ir")
        .arg(&ir_path)
        .arg("-x")
        .arg("c")
        .arg(&support)
        .arg("-frandom-seed=tsnative")
        .args(build_id_arguments(target));
    if let Some(linker) = linker_name(target) {
        command.arg(format!("-fuse-ld={linker}"));
    }
    let status = command
        .arg("-o")
        .arg(&executable)
        .status()
        .map_err(|error| format!("cannot start clang: {error}"))?;
    if !status.success() {
        return Err(format!(
            "clang failed while building {}",
            executable.display()
        ));
    }
    Ok(executable)
}

fn remove_dir_if_exists(path: &Path) -> Result<(), String> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot clean {}: {error}", path.display())),
    }
}

fn first_difference(left: &[u8], right: &[u8]) -> usize {
    let common = left.len().min(right.len());
    let mut offset = 0;
    while offset < common && left[offset] == right[offset] {
        offset += 1;
    }
    offset
}

fn line_at(bytes: &[u8], line: usize) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .nth(line.saturating_sub(1))
        .unwrap_or("<end of file>")
        .to_owned()
}

fn hex_slice(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn report_text_difference(label: &str, first: &[u8], second: &[u8]) {
    let offset = first_difference(first, second);
    let line = 1 + first[..offset.min(first.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count();
    eprintln!(
        "  {label}: first difference at byte {offset} (line {line}); sizes {} vs {} bytes",
        first.len(),
        second.len()
    );
    eprintln!("    first:  {}", line_at(first, line));
    eprintln!("    second: {}", line_at(second, line));
}

fn report_binary_difference(label: &str, first: &[u8], second: &[u8]) {
    let offset = first_difference(first, second);
    let start = offset.saturating_sub(8);
    let first_end = (offset + 16).min(first.len());
    let second_end = (offset + 16).min(second.len());
    eprintln!(
        "  {label}: first difference at byte {offset}; sizes {} vs {} bytes",
        first.len(),
        second.len()
    );
    eprintln!("    first:  {}", hex_slice(&first[start..first_end]));
    eprintln!("    second: {}", hex_slice(&second[start..second_end]));
}

fn run_repro_check(source_path: &str, target: &Target) -> Result<(), String> {
    let source_name = Path::new(source_path)
        .file_stem()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "source path has no valid file name".to_owned())?;
    let root = Path::new("target").join("repro-check").join(source_name);
    let first_dir = root.join("first");
    let second_dir = root.join("second");
    remove_dir_if_exists(&root)?;
    fs::create_dir_all(&first_dir).map_err(|error| {
        format!(
            "cannot create reproducibility directory {}: {error}",
            first_dir.display()
        )
    })?;
    fs::create_dir_all(&second_dir).map_err(|error| {
        format!(
            "cannot create reproducibility directory {}: {error}",
            second_dir.display()
        )
    })?;
    let source_bytes =
        fs::read(source_path).map_err(|error| format!("cannot read {source_path}: {error}"))?;
    let first_source = first_dir.join(format!("{source_name}.ts"));
    let second_source = second_dir.join(format!("{source_name}.ts"));
    for (path, bytes) in [
        (&first_source, &source_bytes),
        (&second_source, &source_bytes),
    ] {
        fs::write(path, bytes)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }
    let first_source = first_source
        .to_str()
        .ok_or_else(|| "first source path is not valid UTF-8".to_owned())?;
    let second_source = second_source
        .to_str()
        .ok_or_else(|| "second source path is not valid UTF-8".to_owned())?;

    let first = build_native_in_dir(first_source, target, &first_dir, None).map_err(|error| {
        format!(
            "first build failed; artifacts preserved in {}: {error}",
            first_dir.display()
        )
    })?;
    let second =
        build_native_in_dir(second_source, target, &second_dir, None).map_err(|error| {
            format!(
                "second build failed; artifacts preserved in {}: {error}",
                second_dir.display()
            )
        })?;
    let first_ir = fs::read(first.with_extension("ll"))
        .map_err(|error| format!("cannot read first LLVM artifact: {error}"))?;
    let second_ir = fs::read(second.with_extension("ll"))
        .map_err(|error| format!("cannot read second LLVM artifact: {error}"))?;
    let first_executable =
        fs::read(&first).map_err(|error| format!("cannot read first executable: {error}"))?;
    let second_executable =
        fs::read(&second).map_err(|error| format!("cannot read second executable: {error}"))?;
    let ir_equal = first_ir == second_ir;
    let executable_equal = first_executable == second_executable;

    if !ir_equal || !executable_equal {
        eprintln!(
            "reproducibility mismatch; artifacts preserved in {} and {}",
            first_dir.display(),
            second_dir.display()
        );
        if !ir_equal {
            report_text_difference("LLVM IR", &first_ir, &second_ir);
        }
        if !executable_equal {
            report_binary_difference("executable", &first_executable, &second_executable);
        }
        return Err(format!(
            "reproducibility mismatch: LLVM IR {}, executable {}",
            if ir_equal { "identical" } else { "differing" },
            if executable_equal {
                "identical"
            } else {
                "differing"
            }
        ));
    }

    println!(
        "normalization: fixed LLVM module ID/source filename, linker build ID disabled, no post-build stripping"
    );
    println!(
        "artifacts: {} and {} ({}, {} bytes)",
        first.display(),
        second.display(),
        target.triple(),
        first_executable.len()
    );
    remove_dir_if_exists(&root)?;
    Ok(())
}

fn main() -> ExitCode {
    let mut arguments = env::args().skip(1);
    let Some(command) = arguments.next() else {
        print_usage();
        return ExitCode::from(2);
    };

    if command == "--version" {
        println!("tsnative 0.1.0");
        return ExitCode::SUCCESS;
    }
    if command == "doctor" {
        if arguments.next().is_some() {
            eprintln!("error: doctor does not accept positional arguments");
            print_usage();
            return ExitCode::from(2);
        }
        return run_doctor();
    }

    let Some(source_path) = arguments.next() else {
        print_usage();
        return ExitCode::from(2);
    };
    let mut target = Target::host();
    let mut output = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--target" => {
                let Some(triple) = arguments.next() else {
                    eprintln!("error: --target requires a target triple");
                    return ExitCode::from(2);
                };
                target = match Target::parse(&triple) {
                    Ok(target) => target,
                    Err(error) => {
                        eprintln!("error: {error}");
                        return ExitCode::from(2);
                    }
                };
            }
            "-o" | "--output" => {
                let Some(path) = arguments.next() else {
                    eprintln!("error: {argument} requires an output path");
                    return ExitCode::from(2);
                };
                output = Some(PathBuf::from(path));
            }
            _ => {
                eprintln!("error: unexpected argument: {argument}");
                return ExitCode::from(2);
            }
        }
    }

    if !matches!(
        command.as_str(),
        "check" | "build" | "run" | "repro-check" | "emit-ir"
    ) {
        eprintln!("error: unknown command: {command}");
        print_usage();
        return ExitCode::from(2);
    }
    if let Err(error) = fs::metadata(&source_path) {
        eprintln!("error: cannot read {source_path}: {error}");
        return ExitCode::from(1);
    }

    if command == "build" || command == "run" {
        let executable = match build_native(&source_path, &target, output.as_deref()) {
            Ok(executable) => executable,
            Err(error) => {
                eprintln!("error: {error}");
                return ExitCode::from(1);
            }
        };
        if command == "build" {
            println!("built {}", executable.display());
            return ExitCode::SUCCESS;
        }
        return match Command::new(&executable).status() {
            Ok(status) => status
                .code()
                .and_then(|code| u8::try_from(code).ok())
                .map(ExitCode::from)
                .unwrap_or_else(|| ExitCode::from(1)),
            Err(error) => {
                eprintln!("error: cannot run {}: {error}", executable.display());
                ExitCode::from(1)
            }
        };
    }
    if command == "repro-check" {
        if output.is_some() {
            eprintln!("error: repro-check does not accept an output path");
            return ExitCode::from(2);
        }
        return match run_repro_check(&source_path, &target) {
            Ok(()) => {
                println!("reproducible: LLVM IR and executable are byte-identical");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::from(1)
            }
        };
    }
    if command == "check" {
        let source = match fs::read_to_string(&source_path) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("error: cannot read {source_path}: {error}");
                return ExitCode::from(1);
            }
        };
        let program = match parse(&source) {
            Ok(program) => program,
            Err(error) => {
                eprintln!("error: {error}");
                return ExitCode::from(1);
            }
        };
        let typed_program = match check(&program) {
            Ok(program) => program,
            Err(error) => {
                eprintln!("error: {error}");
                return ExitCode::from(1);
            }
        };
        return match lower(&typed_program) {
            Ok(mir_program) => {
                println!(
                    "checked {} function(s), {} MIR block(s) for target {}",
                    mir_program.functions.len(),
                    mir_program
                        .functions
                        .iter()
                        .map(|function| function.blocks.len())
                        .sum::<usize>(),
                    target.triple()
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::from(1)
            }
        };
    }
    let source = match fs::read_to_string(&source_path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("error: cannot read {source_path}: {error}");
            return ExitCode::from(1);
        }
    };
    let mir_program = match compile_source(&source) {
        Ok(program) => program,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(1);
        }
    };
    match emit_for_target(&mir_program, Some(target.triple())) {
        Ok(llvm) => {
            print!("{llvm}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}
