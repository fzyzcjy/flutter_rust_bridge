# Native assets

Native Assets are the Dart/Flutter build hooks mechanism for building and bundling native code assets.
In flutter_rust_bridge, this is a compilation backend: it controls how the Rust library is built and packaged.
It does not replace the core bridge code generator.

:::info
The flutter_rust_bridge Native Assets backend is available through `--integration-backend native-assets`.
Use `flutter_rust_bridge_codegen >= 2.13.0-beta.2` and a Flutter/Dart SDK that supports build hooks and code assets.
:::

## Usage

Generate a project with:

```bash
flutter_rust_bridge_codegen create my_app --integration-backend native-assets
```

Or integrate into an existing project with:

```bash
flutter_rust_bridge_codegen integrate --integration-backend native-assets
```

For standard Flutter and Dart projects, the generated `hook/build.dart` uses
[`flutter_rust_bridge_hooks`](https://pub.dev/packages/flutter_rust_bridge_hooks).
That package wraps [`native_toolchain_rust`](https://pub.dev/packages/native_toolchain_rust),
which compiles the Rust crate with Cargo and registers the result as a
Dart/Flutter code asset.

If the project already has `hook/build.dart`, `integrate` preserves it and prints a warning instead of modifying it. Add `FlutterRustBridgeNativeAssetsBuilder` to the existing hook manually; see the generated hook from a new Native Assets project for the required call.

For existing projects that already use Cargokit, see [Migrate from Cargokit to Native Assets](migrate-cargokit-to-native-assets).

## OHOS

Community-maintained OHOS Native Assets support is proposed in
[PR #3553](https://github.com/fzyzcjy/flutter_rust_bridge/pull/3553); it is not
yet included in the upstream code generator. The implementation uses
[`flutter_rust_bridge_hooks_ohos`](https://pub.dev/packages/flutter_rust_bridge_hooks_ohos)
and [`native_toolchain_rust_ohos`](https://pub.dev/packages/native_toolchain_rust_ohos)
to build the Rust library for the HAP. Standard projects continue to use
`flutter_rust_bridge_hooks` and do not acquire OHOS dependencies.

Until the implementation is merged and the maintainer publishes the OHOS hooks
package to pub.dev, add it through Git in the `pubspec.yaml` of the package
that contains `hook/build.dart`:

```yaml
dependencies:
  flutter_rust_bridge_hooks_ohos:
    git:
      url: https://github.com/star4277/flutter_rust_bridge.git
      ref: feat/ohos-native-assets-hooks
      path: frb_hooks_ohos
```

The contributor's code generator already adds this Git dependency. For manual
setup or migration, add or replace the OHOS hooks entry as shown above. Keep
other dependencies and run `flutter pub get`. The Git dependency alone does
not change the upstream generator's behavior.

After merging and publication by the maintainer, replace the Git entry with a
hosted dependency by removing that entry and running:

```bash
flutter pub add flutter_rust_bridge_hooks_ohos
```

Use this import in the hook:

```dart
import 'package:flutter_rust_bridge_hooks_ohos/flutter_rust_bridge_hooks_ohos.dart';
```

The builder is still `FlutterRustBridgeNativeAssetsBuilder`. Remove the
standard hooks dependency if you no longer use it. For project generation,
the complete build hook, Rust target configuration, and HAP verification, see
[HarmonyOS setup: Native Assets](../../guides/miscellaneous/harmony-os.md#native-assets-community-maintained).

## Rust crate requirements

The Rust crate must be buildable by Cargo for the requested target platform.
For `native_toolchain_rust`, the crate needs a library target that can produce both static and dynamic artifacts:

```text
[lib]
crate-type = ["staticlib", "cdylib"]
```

The crate also needs a `rust-toolchain.toml` that pins a concrete Rust toolchain and lists the supported targets.
Do not rely on a floating `stable`, `beta`, or `nightly` channel for reproducible build hooks.
