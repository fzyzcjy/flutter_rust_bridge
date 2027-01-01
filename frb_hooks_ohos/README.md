# flutter_rust_bridge_hooks_ohos

A Native Assets build hook for Flutter Rust Bridge on OHOS. The standard
`frb_hooks` and the OHOS-specific `frb_hooks_ohos` are separate packages in the
FRB Melos workspace. This package delegates Rust compilation to
[`native_toolchain_rust_ohos`](https://pub.dev/packages/native_toolchain_rust_ohos)
and uses a short output path on Windows.

## Dependencies

Use this package with an OHOS-enabled Flutter SDK. In the package that contains
`hook/build.dart`, replace `flutter_rust_bridge_hooks` with the OHOS hook from
this FRB fork:

```yaml
dependencies:
  flutter_rust_bridge_hooks_ohos:
    git:
      url: https://github.com/star4277/flutter_rust_bridge.git
      path: frb_hooks_ohos
      ref: feat/ohos-native-assets-hooks
```

For reproducible builds, pin `ref` to a reviewed commit. For local development
with the application next to the FRB checkout, replace the `git` block with
`path: ../flutter_rust_bridge/frb_hooks_ohos`. If you switch back to a standard
Flutter SDK, restore the standard hook and its import.

The OHOS hook re-exports the official `hooks` API and uses
`native_toolchain_rust_ohos` from pub.dev, which depends on `code_assets_ohos`.
Remove any legacy GitCode overrides for `hooks` or `code_assets`.
`code_assets_ohos` 1.2.1 requires `hooks` 2.0.2, so the other dependencies in
your application must allow that version. For plugins with independently
resolved example apps, check the example's dependencies as well.

After changing the dependency or Git ref, run `fvm flutter pub get` in the
consumer project.

## Build Hook

Generate the bindings with an FRB code generator that matches your runtime.
Add this to `hook/build.dart`:

```dart
import 'package:flutter_rust_bridge_hooks_ohos/flutter_rust_bridge_hooks_ohos.dart';

Future<void> main(List<String> args) async {
  await build(args, (input, output) async {
    await const FlutterRustBridgeNativeAssetsBuilder(
      assetName: 'src/rust/frb_generated.io.dart',
      cratePath: 'rust',
    ).run(input: input, output: output);
  });
}
```

`assetName` is relative to `lib/`. It must match the generated IO binding and
its native asset identifier. Update it if you move the generated bindings.
`cratePath` is relative to the root of the package containing the hook.

The hook builds and registers the Rust library as a native asset. It does not
generate FRB bindings or create the OHOS application project.

## Rust and OHOS SDK Setup

The Rust crate (in `rust/` by default) needs:

- A `Cargo.toml` with `cdylib` in `[lib].crate-type` for OHOS. Keep `staticlib`
  if another platform needs it.
- A `rust-toolchain.toml` with an installable, pinned Rust version and the OHOS
  targets you build for. Do not use an unpinned `stable`, `beta`, or `nightly`.
- `rustup`, Rust standard libraries for the selected targets, and the OHOS
  native build tools.

Switching hooks does not replace the FRB runtime dependency. To test the
runtime from a local checkout, point the app's Dart dependency at
`../flutter_rust_bridge/frb_dart` and use the same checkout in `rust/Cargo.toml`:

```toml
[dependencies]
flutter_rust_bridge = { version = "=2.14.0-beta.2", path = "../../flutter_rust_bridge/frb_rust" }
```

Adjust the path relative to `Cargo.toml`. Use a matching code generator and
set `auto_upgrade_dependency: false` in `flutter_rust_bridge.yaml` to keep the
generator from replacing local dependencies.

The builder uses `OHOS_SDK_HOME` when it reaches the hook process. Set it to
the native SDK directory that contains `llvm/` and `sysroot/`:

```powershell
$env:OHOS_SDK_HOME = 'D:\Huawei\SDK\20\native'
fvm flutter pub get
fvm flutter build hap
```

Some OHOS Flutter SDKs filter this variable from the hook environment. In that
case the builder derives the SDK from Flutter's `native/llvm/bin/clang[.exe]`
setting and checks for `build/cmake/ohos.toolchain.cmake`. The resolved path is
passed to Cargo and Rust build scripts as `OHOS_SDK_HOME`. Flutter still needs
to be configured with a valid OHOS SDK and C compiler.

Avoid spaces in the project, SDK, Rust toolchain, and temporary directory paths.
On Windows the hook produces Cargo artifacts under `frb_native_assets_<hash>/`
in the system temporary directory.

## Options

| Option | Default | Description |
| --- | --- | --- |
| `assetName` | `src/rust/frb_generated.io.dart` | Generated binding path relative to `lib/`. |
| `cratePath` | `rust` | Rust crate path relative to the package root. |
| `buildMode` | `FlutterRustBridgeBuildMode.release` | Rust build mode. Set `debug` explicitly when needed; this does not follow Flutter's build mode. |
| `enableDefaultFeatures` | `true` | Enable Cargo's default features. |
| `features` | `[]` | Extra Cargo features. |
| `extraCargoBuildArgs` | `[]` | Extra `cargo build` arguments. |
| `extraCargoEnvironmentVariables` | `{}` | Extra Cargo environment variables; these override platform defaults with the same names. |
| `assetRouting` | `[ToAppBundle()]` | Native asset routing. Keep the default for ordinary OHOS applications. |

## Platform Detection and Build Locking

- `OS.ohos` selects OHOS directly. Some OHOS Flutter SDKs report `OS.linux`
  instead; in that case the presence of `build/cmake/ohos.toolchain.cmake`
  under the configured compiler's native SDK identifies OHOS. Otherwise the
  builder uses the Linux GNU target.
- `OHOS_SDK_HOME` does not select the platform. SDKs should report `OS.ohos`
  explicitly where possible, because compiler-based detection cannot
  distinguish an actual Linux build using an OHOS compiler.
- Builds for the same output directory wait on a file lock. Different output
  directories can build independently. The lock is released even if a build
  fails.
- Do not remove the temporary output directory during a build. Flutter's
  Native Assets workflow packages the final library.

For the full setup and verification steps, see the
[HarmonyOS guide](../website/docs/guides/miscellaneous/harmony-os.md#native-assets-community-maintained).
