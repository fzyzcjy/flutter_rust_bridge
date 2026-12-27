# FVM Skip Redundant Install

## Purpose

Verify with a real FVM that `flutter_rust_bridge_codegen generate` runs `fvm install` when the SDK linked to the project is not set up or does not match `.fvmrc`, and does not run it once the pinned SDK is set up, including a fork pin with a `@channel` alias.

## Source

- Context: [#3542](https://github.com/fzyzcjy/flutter_rust_bridge/issues/3542), [#3575](https://github.com/fzyzcjy/flutter_rust_bridge/pull/3575)
- Related docs or skills: `frb_codegen/src/library/commands/fvm.rs`

## When To Run

Run after changing FVM detection or installation in the code generator, or after an FVM major upgrade that may change its cache layout or its setup marker.

## Preconditions

- Repository: `fzyzcjy/flutter_rust_bridge`
- Required checkout state: clean checkout with submodules initialized.
- Required credentials or account state: none.
- Required device or simulator state: none.
- Network access to GitHub and the Flutter artifact storage.
- A disposable machine or container is recommended: the test adds an FVM fork and downloads several GB of Flutter SDKs into a separate FVM cache.

## Environment

- OS: macOS or Linux with a POSIX shell.
- Flutter: installed by the test through FVM (3.47.0).
- Dart: the one bundled with that Flutter.
- Rust: record `rustc --version` and `cargo --version`.
- FVM: 4.x, record `fvm --version`.
- Device or simulator: not required.
- Browser or external service: not required.

## Preparation

Run from the repository root.

```bash
git submodule update --init --recursive
cargo build -p flutter_rust_bridge_codegen

export FVM_CACHE_PATH="$(mktemp -d)"
echo "disposable FVM cache: $FVM_CACHE_PATH"
export GEN="$PWD/target/debug/flutter_rust_bridge_codegen"
export LOGS="$PWD/target/manual_test_fvm"
mkdir -p "$LOGS"

cp -r frb_example/dart_minimal frb_example/dart_minimal_fvm_manual
printf '\n[workspace]\n' >> frb_example/dart_minimal_fvm_manual/rust/Cargo.toml
cd frb_example/dart_minimal_fvm_manual
# Without its own `.fvmrc`, `fvm use` would rewrite the one at the repository root
echo '{"flutter": "3.47.0"}' > .fvmrc

run() {
  status=0; RUST_LOG=info "$GEN" generate > "$LOGS/$1.log" 2>&1 || status=$?
  echo "RESULT $1 exit=$status installs=$(grep -c 'Installing Flutter version via FVM' "$LOGS/$1.log") link=$(readlink .fvm/flutter_sdk)"
}
```

## Test Data

- Input files, API examples, account fixtures, or generated assets: the disposable copy of `frb_example/dart_minimal` made in Preparation.
- Reset procedure before each run: run Cleanup, then Preparation.

## Steps

1. Link an SDK without setting it up, then generate.

   ```bash
   fvm use 3.47.0 --skip-setup --skip-pub-get --force
   test -x .fvm/flutter_sdk/bin/flutter && echo has-bin-flutter
   test -d .fvm/flutter_sdk/bin/cache/dart-sdk/bin && echo set-up || echo not-set-up
   run step1
   test -d .fvm/flutter_sdk/bin/cache/dart-sdk/bin && echo set-up || echo not-set-up
   ```

2. Generate again with the SDK set up.

   ```bash
   run step2
   ```

3. Pin a fork version with a channel alias.

   ```bash
   fvm fork add myfork https://github.com/flutter/flutter.git
   fvm use myfork/3.47.0@stable --skip-pub-get --force
   cat .fvmrc
   run step3
   ```

4. Pin the upstream version while the project is still linked to the fork.

   ```bash
   sed -i.bak 's#"flutter": *"[^"]*"#"flutter": "3.47.0"#' .fvmrc
   readlink .fvm/flutter_sdk
   run step4
   ```

5. Generate once more.

   ```bash
   run step5
   ```

6. Check the directory FVM uses for a non-fork pin with a channel alias.

   ```bash
   fvm install 3.47.0@beta --no-setup
   ls "$FVM_CACHE_PATH/versions" "$FVM_CACHE_PATH/versions/myfork"
   ```

## Expected Result

- Every `RESULT` line has `exit=0`.
- Step 1 prints `has-bin-flutter`, `not-set-up`, then `installs=1`, then `set-up`.
- Steps 2, 3 and 5 report `installs=0`. In step 3 the link ends in `versions/myfork/3.47.0`.
- Step 4 reports `installs=1` and the link now ends in `versions/3.47.0`.
- Step 6 lists `3.47.0`, `3.47.0@beta` and `myfork`, and `3.47.0` under `myfork`.

## Failure Criteria

The test fails if an `installs=` count or a link differs from the expected result, or `generate` exits non-zero because of FVM. A failed SDK download or clone is a blocked run, not a product failure.

## Results To Capture

- Output of `fvm --version`, `rustc --version`, `cargo --version`.
- Output of every step and the `$LOGS/step*.log` files.
- Final `git status --short` output after Cleanup.

## Troubleshooting

- If `fvm use` reports success but the copy has no `.fvm` directory, the copy has no `.fvmrc` of its own and FVM used the one at the repository root.
- A first-time SDK clone can take more than ten minutes on a slow connection.

## Cleanup

Return to the repository root and move the test copy and logs out of the checkout, then delete them together with the disposable FVM cache printed in Preparation using your usual tools. The fork added in step 3 can be removed with `fvm fork remove myfork`.

```bash
cd ../..
fvm fork remove myfork
trash_dir="$(mktemp -d)"
mv frb_example/dart_minimal_fvm_manual target/manual_test_fvm "$trash_dir"/
git status --short
```

## Future Automation

This could become a CI job on Linux. It stays manual for now because it downloads several GB of Flutter SDKs.
