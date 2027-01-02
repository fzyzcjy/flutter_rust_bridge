@TestOn('browser')
import 'dart:js_interop';

import 'package:flutter_rust_bridge/src/droppable/_web.dart';
import 'package:flutter_rust_bridge/src/platform_utils/_web.dart';
import 'package:test/test.dart';

void main() {
  late List<int> released;
  setUp(() => released = []);

  // Every object counts as collected as soon as it is attached.
  setUpAll(
    () => jsEval('''
      window.FinalizationRegistry = class {
        constructor(callback) { this.callback = callback; }
        register(target, token) { this.callback(token); }
      };
    '''),
  );

  test('a finalizer releases nothing while another page is in the window', () {
    final ownPage = JSObject();
    JSAny? page = ownPage;
    final finalizer = CrossPlatformFinalizer(
      released.add,
      currentPage: () => page,
    );

    page = JSObject();
    finalizer.attachCrossPlatform(Object(), 1);
    page = ownPage;
    finalizer.attachCrossPlatform(Object(), 2);
    page = JSObject();
    finalizer.attachCrossPlatform(Object(), 3);

    expect(released, [2]);
  });

  test('a finalizer releases in its own page', () {
    CrossPlatformFinalizer(released.add).attachCrossPlatform(Object(), 1);

    expect(released, [1]);
  });

  test('a finalizer releases in a worker, which has no page', () {
    CrossPlatformFinalizer(
      released.add,
      currentPage: () => null,
    ).attachCrossPlatform(Object(), 1);

    expect(released, [1]);
  });
}
