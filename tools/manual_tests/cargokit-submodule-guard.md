# Cargokit Submodule Guard

## Purpose

Verify that building the code generator from a Git checkout fails with an actionable diagnostic when its Cargokit submodules are not initialized, and succeeds after initialization.

## Source

- Context: [PR #3531](https://github.com/fzyzcjy/flutter_rust_bridge/pull/3531).

## When To Run

Run after changing the build script or moving the embedded Cargokit templates.

## Preconditions

Start from the repository root on a revision containing `frb_codegen/build.rs`. Network access is needed to fetch submodules and any uncached Cargo dependencies.

## Environment

Use Git, Bash, and the repository's Rust/Cargo toolchain. Flutter, Dart, and a device are not required.

## Preparation

Create a disposable clone without initializing submodules. Copy the build script from the current checkout so this also works for local changes that have not been committed.

```bash
test_dir=$(mktemp -d)
git clone --quiet --shared --no-recurse-submodules . "$test_dir/checkout"
cp frb_codegen/build.rs "$test_dir/checkout/frb_codegen/build.rs"
cd "$test_dir/checkout"
git submodule status --recursive
```

## Test Data

Use the two Cargokit gitlinks from the cloned revision. Both status lines must start with `-` before the first build.

## Steps

1. Check the crate before initializing the submodules. Capture the output and exit code.

   ```bash
   cargo check --locked -p flutter_rust_bridge_codegen > "$test_dir/missing.log" 2>&1
   echo "exit=$?"
   cat "$test_dir/missing.log"
   ```

2. Initialize the submodules and repeat the same check.

   ```bash
   git submodule update --init --recursive
   git submodule status --recursive
   cargo check --locked -p flutter_rust_bridge_codegen > "$test_dir/populated.log" 2>&1
   echo "exit=$?"
   cat "$test_dir/populated.log"
   ```

## Expected Result

- The first check exits nonzero with `Cargokit git submodules are missing or empty`, lists `assets/integration_template/cargokit/app/rust_builder/cargokit` and `assets/integration_template/cargokit/plugin/cargokit`, and recommends `git submodule update --init --recursive`.
- The second check exits zero. Both status lines show initialized submodules.

## Failure Criteria

Fail if the first check succeeds, omits an affected path or the recovery command, or the second check still fails with the guard diagnostic. Report dependency download or toolchain failures separately as setup blockers.

## Results To Capture

Record `rustc --version`, `git --version`, both submodule status outputs, both exit codes, and the two Cargo logs.

## Cleanup

Return to the original checkout, save the two logs with the test results, and remove the disposable clone under `$test_dir`.

## Future Automation

The Rust integration test covers detection and diagnostics with temporary fixtures. This manual test also verifies the actual Git and Cargo recovery workflow.
