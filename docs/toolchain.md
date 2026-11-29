# Toolchain Contract

`tsnative doctor` verifies the pinned local environment before compilation:

- Rust 1.93.1 from `rust-toolchain.toml`, including `rustfmt`.
- Clang/LLVM 15.0.7 on `PATH` (CI pins Ubuntu package `1:15.0.7-14build3`; override the executable with `TSNATIVE_CLANG`).
- LLD 15.0.7 on `PATH` when the target uses LLD (CI pins Ubuntu package `1:15.0.7-14build3`; override with `TSNATIVE_LINKER`).
- `tsnative-support` 1.0.0 with ABI 1 in `core/runtime.h`.
- A host target that resolves to a documented target triple.

The command exits nonzero when a tool is missing, a version differs from the pin, or a
support file/version is invalid. Version output is included in successful diagnostics so
CI failures can be reproduced. CI explicitly runs `doctor` before formatting or any test
suite, so the `TSNATIVE_EXPECTED_CLANG_VERSION` and `TSNATIVE_EXPECTED_LLD_VERSION`
environment values are enforced. See [conformance.md](conformance.md) for the full M5
toolchain and reproducibility contract.
