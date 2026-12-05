import 'package:flutter_package_native_assets/flutter_package_native_assets.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  // Regression test for #3379: loads the code asset without
  // FRB_DART_LOAD_EXTERNAL_LIBRARY_NATIVE_LIB_DIR.
  test('RustLib.init loads the native asset', () async {
    await RustLib.init();
    expect(greet(name: 'Tom'), 'Hello, Tom!');
  });
}
