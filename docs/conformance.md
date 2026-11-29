# Deterministic Conformance

This document defines the M5 build-reproducibility and cross-language conformance suite.

## Pinned toolchain

| Component | Version | Pin location |
| --- | --- | --- |
| Rust | 1.93.1 (`rustfmt`) | `rust-toolchain.toml` |
| LLVM/Clang | 15.0.7 (`1:15.0.7-14build3`) | CI install step, `TSNATIVE_EXPECTED_CLANG_VERSION` |
| LLD | 15.0.7 (`1:15.0.7-14build3`) | CI install step, `TSNATIVE_EXPECTED_LLD_VERSION` |
| `tsnative-support` | 1.0.0 (ABI 1) | `tsnative-support/VERSION`, `runtime.h` |
| Node.js (TypeScript reference) | 24.16.0 | CI install step |
| TypeScript | 5.9.3 | `tests/conformance/typescript/package.json`, lockfile |
| `@types/node` | 24.19.4 | `tests/conformance/typescript/package.json`, lockfile |
| Go (Go reference) | 1.26.11 | CI install step |

The pinned CI host target is `x86_64-unknown-linux-gnu`. The compiler also detects
`x86_64-apple-darwin` and `aarch64-apple-darwin` hosts, but only the Linux target is
verified in CI.

`tsnative doctor` reports and enforces the Rust, Clang, LLD, and support-library versions.
CI installs the exact Ubuntu package versions above and runs `cargo run -p tsnative-cli -- doctor`
before any test suite, so the `TSNATIVE_EXPECTED_*` variables are actually enforced.
The linker version is checked only when LLD is selected. Override the expected versions
with `TSNATIVE_EXPECTED_CLANG_VERSION` and `TSNATIVE_EXPECTED_LLD_VERSION` when using
an equivalent local installation. Override the executables with `TSNATIVE_CLANG` and
`TSNATIVE_LINKER`.

## Reproducible builds

```sh
export TSNATIVE_CLANG=clang
export TSNATIVE_LINKER=lld
cargo run -q -p tsnative-cli -- doctor
cargo run -q -p tsnative-cli -- repro-check tests/fixtures/fib_main.ts
```

`repro-check`:

1. Removes `target/repro-check/<fixture>/` and creates two clean `first` and `second`
   directories.
2. Copies the same source bytes into each directory, so the two builds also use
   different absolute source paths.
3. Emits LLVM IR with a fixed module ID and source filename.
4. Compiles and links with the same pinned Clang and LLD, using
   `-frandom-seed=tsnative` and the target-specific build-ID suppression flag.
5. Compares LLVM IR and executables byte-for-byte. No post-build stripping is used.
6. On mismatch, preserves both directories and reports the first differing byte and
   surrounding context (or the first differing IR line). On success, removes the
   directories.

The reproducibility integration test is
`crates/cli/tests/reproducibility.rs`.

## Normalization rules

| Rule | Why it is necessary |
| --- | --- |
| `ModuleID = 'tsnative'`, `source_filename = "tsnative"` in generated IR | LLVM otherwise records environment-dependent absolute paths. |
| `-Wl,--build-id=none` on ELF, `-Wl,-no_uuid` on Mach-O | Build IDs/UUIDs are link-layout metadata and must not affect artifact identity. |
| `-frandom-seed=tsnative` | Clang can use random seeds for generated local symbol names; a fixed seed makes them stable. |
| `-fuse-ld=lld` with the pinned LLD | Linker versions can change section layout and metadata. |
| No post-build stripping | Preserves the pinned toolchain `.comment` data as evidence; only explicitly disabled metadata is removed. |

The compiler currently emits no debug info or timestamps, so there are no timestamp
fields to normalize.

## Canonical fixture format

Fixtures are UTF-8 `.ts` files. Leading `# key: value` lines are metadata; everything
after the header is a program in the supported TypeScript subset.

```text
# name: fib10
# stdout: 55\n
# exit: 0
# tags: arithmetic,control-flow,recursion
function fib(n: number): number {
    if (n < 2) {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

function main(): number {
    return fib(10);
}
```

- `name`: unique fixture identifier.
- `stdout`: expected canonical stdout. `\n` and `\t` escapes are decoded; an empty
  value means no stdout.
- `exit`: expected process exit code. Accepted programs use `0`; rejected programs
  use `1`.
- `tags`: comma-separated metadata used for documentation and selection.

Canonical stdout is the C `printf("%.17g\n", result)` representation: 17 significant
digits with trailing zeros removed, decimal notation for exponents in `[-4, 17)`,
and scientific notation otherwise. Integer-valued `f64` results are printed as plain
integers. Each implementation emits one trailing newline. `stderr` is intentionally
not compared because diagnostic wording is implementation-specific.

Canonical fixtures live in `tests/conformance/fixtures/`. Property regressions live
in `tests/conformance/regressions/` and are also loaded by the conformance suite.

## Reference implementations

- Rust: `crates/conformance/src/eval.rs` and `crates/conformance/src/main.rs`.
- TypeScript: `tests/conformance/typescript/main.ts`, compiled with pinned TypeScript 5.9.3
  to `target/conformance/typescript/main.js`.
- Go: `tests/conformance/go/main.go`.
- Native: the `tsnative` binary built from `crates/cli`.

Each reference implementation is a small independent evaluator for the documented
subset. The harness in `crates/conformance/src/runner.rs` runs all four implementations
against every fixture and compares stdout and exit code. The Go runner is built once
into `target/conformance/tsnative-go-reference`; the TypeScript runner is installed with
`npm ci`, typechecked with `tsc --noEmit`, and built with `tsc` before any fixture runs.

## Running tests locally

```sh
cargo run -p tsnative-cli -- doctor
npm ci --prefix tests/conformance/typescript
npm run typecheck --prefix tests/conformance/typescript
cargo fmt --all -- --check
cargo test --workspace

cargo test -p tsnative-cli --test reproducibility
cargo test -p tsnative-cli --test conformance
cargo test -p tsnative-cli --test properties
```

Individual references can be debugged directly:

```sh
cargo run -q -p tsnative-conformance-rust -- tests/conformance/fixtures/fib10.ts
node target/conformance/typescript/main.js tests/conformance/fixtures/fib10.ts
(cd tests/conformance/go && go build -o ../../../target/conformance/tsnative-go-reference .)
target/conformance/tsnative-go-reference tests/conformance/fixtures/fib10.ts
```

The test harness builds the TypeScript and Go runners automatically; the commands above
are only for manual debugging.

## Reproducing failures

- Conformance mismatch: the test prints each implementation's stdout, stderr, and exit
  code, and preserves temporary artifacts under `target/conformance/cases/`.
- Reproducibility mismatch: the test preserves `target/repro-check/<fixture>/first`
  and `/second` and shows the first differing byte or IR line.
- Property mismatch: the deterministic seed is printed. The failing program is written
  to `tests/conformance/regressions/<name>.ts` and rerun as a normal conformance
  fixture by subsequent test runs.

## Supported domain and limitations

- Canonical fixtures additionally cover operator precedence, parentheses, fractional and
  large/small magnitudes, negative results, boolean equality (compiled as `icmp eq i1`),
  nested branches, deeper recursion, and malformed/rejected programs.
- The deterministic property generator produces 64 compositional programs from the same
  seed. Invariants checked before comparison are: regeneration is byte-identical, every
  generated program type-checks, every result is finite, and the Rust reference agrees
  with the expected canonical stdout. Divisors are nonzero literals; `NaN`, infinities,
  and negative zero are not generated.
- On a property failure, the harness applies deterministic AST shrinking, recomputes the
  expected value from the Rust reference, and preserves the smallest failing program as
  a regression fixture tagged with `shrink-<count>`.
- The subset has no loops, strings, objects, arrays, modules, or exception handling;
  conformance fixtures do not expand that domain.
- Rejection fixtures check stable exit behavior and empty stdout, not diagnostic text.
- Byte identity is required only for repeated builds of the pinned host target with the
  pinned toolchains. Cross-language byte identity is explicitly out of scope.
- The M4 native pipeline was present but its host target was hardcoded to macOS; the
  host detection was corrected so the Linux CI target can execute the M5 suites. No
  M4 functionality was bypassed.
