import 'dart:isolate';

import 'package:flutter_rust_bridge/src/utils/port_generator.dart';
import 'package:test/test.dart';

void main() {
  test('stream port generator distinguishes repeated function names', () {
    final first = ExecuteStreamPortGenerator.create('function');
    final second = ExecuteStreamPortGenerator.create('function');

    expect(first, '__frb_streamsink_function_0');
    expect(second, '__frb_streamsink_function_1');
  });

  test('lazy port generator allocates distinct monotonically named ports', () {
    final first = BaseLazyPortIdGenerator.create();
    final second = BaseLazyPortIdGenerator.create();

    final name = RegExp(r'^__frb_lazy_port_[0-9a-f]+(-[0-9a-f]+){3}_\d+$');
    expect(first, matches(name));
    expect(second, matches(name));
    expect(first, isNot(second));
  });

  // An isolate has statics of its own, as a web page has.
  test('lazy port generator gives no two pages the same name', () async {
    final first = await Isolate.run(BaseLazyPortIdGenerator.create);
    final second = await Isolate.run(BaseLazyPortIdGenerator.create);

    expect(first, isNot(second));
  }, testOn: 'vm');
}
