import 'dart:math';

import 'package:meta/meta.dart';

/// {@macro flutter_rust_bridge.internal}
@internal
class ExecuteStreamPortGenerator {
  static final _streamSinkNameIndex = <String, int>{};

  /// {@macro flutter_rust_bridge.internal}
  static String create(String funcName) {
    final nextIndex = _streamSinkNameIndex.update(
      funcName,
      (value) => value + 1,
      ifAbsent: () => 0,
    );
    return '__frb_streamsink_${funcName}_$nextIndex';
  }
}

/// {@macro flutter_rust_bridge.internal}
@internal
class BaseLazyPortIdGenerator {
  static int _nextPort = 0;

  // On the web the name is that of a `BroadcastChannel`: every page of the site
  // that has opened one with the same name gets its messages, while the pointers
  // in them mean something in one page only.
  static final _contextId = List.generate(
    4,
    (_) => Random.secure().nextInt(0x100000000).toRadixString(16),
  ).join('-');

  /// {@macro flutter_rust_bridge.internal}
  static String create() => '__frb_lazy_port_${_contextId}_${_nextPort++}';
}
