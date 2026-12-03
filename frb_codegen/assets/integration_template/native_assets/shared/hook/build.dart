import 'package:REPLACE_ME_FRB_HOOKS_PACKAGE/REPLACE_ME_FRB_HOOKS_PACKAGE.dart';

void main(List<String> args) async {
  await build(args, (input, output) async {
    await const FlutterRustBridgeNativeAssetsBuilder(
      cratePath: 'REPLACE_ME_RUST_CRATE_DIR',
    ).run(input: input, output: output);
  });
}
