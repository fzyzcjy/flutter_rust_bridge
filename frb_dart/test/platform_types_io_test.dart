@TestOn('vm')
import 'dart:ffi' as ffi;

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:test/test.dart';

void main() {
  test('ExternalLibrary.fromDynamicLibrary wraps the given library', () {
    final dynamicLibrary = ffi.DynamicLibrary.process();

    final externalLibrary = ExternalLibrary.fromDynamicLibrary(
      dynamicLibrary,
      debugInfo: '(test)',
    );

    expect(externalLibrary.ffiDynamicLibrary, same(dynamicLibrary));
    expect(externalLibrary.debugInfo, 'by fromDynamicLibrary()(test)');
  });
}
