// AUTO-GENERATED FROM frb_example/pure_dart, DO NOT EDIT

// Two libraries in one isolate: this package's, and a copy of it that plays
// the library of another package.
@TestOn('vm')
library;

import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';
import 'package:frb_example_pure_dart_pde/src/rust/frb_generated.dart';
import 'package:test/test.dart';

import '../../native_symbol_prefix/lib/src/rust/api.dart' as second_api;
import '../../native_symbol_prefix/lib/src/rust/frb_generated.dart' as second;

void main() {
  test('a worker that used only the second library can shut down', () async {
    final copy = await _initBothLibraries();
    expect(await _answer(second_api.add(a: 1, b: 2)), '3');

    // The worker is counted in the second library only; its exit undoes that.
    expect(await _addInWorkerUsingOnly(copy.path), 3);

    expect(await _answer(second_api.add(a: 20, b: 30)), '50');
  });

  test('an isolate is counted in every library it initializes', () async {
    final copy = await _initBothLibraries();

    _countOneMoreIsolateInAndOut(copy);
    expect(await _answer(second_api.add(a: 4, b: 5)), '9');

    // By library and not by entrypoint: the same one, with another library.
    second.RustLib.dispose();
    final another = _copyOf(copy);
    await second.RustLib.init(
      externalLibrary: ExternalLibrary.open(another.path),
    );
    _countOneMoreIsolateInAndOut(another);
    expect(await _answer(second_api.add(a: 6, b: 7)), '13');
  });
}

/// Initializes this package with its library, then the second package with a
/// copy of that library, and returns the copy.
///
/// In this order: an isolate used to be counted in its first library alone.
Future<File> _initBothLibraries() async {
  final first = _builtLibrary();
  final copy = _copyOf(first);
  await RustLib.init(externalLibrary: ExternalLibrary.open(first.path));
  await second.RustLib.init(externalLibrary: ExternalLibrary.open(copy.path));
  addTearDown(() {
    second.RustLib.dispose();
    RustLib.dispose();
  });
  return copy;
}

/// The library that `dart test` builds here: the loader's `ioDirectory`.
File _builtLibrary() {
  const config = RustLib.kDefaultExternalLibraryLoaderConfig;
  final name = Platform.isWindows
      ? '${config.stem}.dll'
      : 'lib${config.stem}.${Platform.isMacOS ? 'dylib' : 'so'}';
  return File.fromUri(
    Directory.current.uri.resolve(config.ioDirectory!).resolve(name),
  );
}

/// A copy of [library] in a directory of its own, which loads as a library of
/// its own: with its own post function and its own isolate count.
File _copyOf(File library) {
  final directory = Directory.systemTemp.createTempSync('frb_two_libraries_');
  addTearDown(() {
    try {
      directory.deleteSync(recursive: true);
    } on FileSystemException {
      // Windows keeps the file of a loaded library.
      if (!Platform.isWindows) rethrow;
    }
  });
  final copy = library.copySync(
    directory.uri.resolve(library.uri.pathSegments.last).toFilePath(),
  );
  expect(
    _createShutdownCallbackOf(copy),
    isNot(_createShutdownCallbackOf(library)),
    reason: 'the copy was not loaded as a library of its own',
  );
  return copy;
}

typedef _ShutdownCallback = Void Function(Pointer<Void>);
typedef _CreateShutdownCallback = Pointer<NativeFunction<_ShutdownCallback>>
    Function();

/// [library]'s `frb_create_shutdown_callback`, the function that holds its
/// isolate count.
Pointer<NativeFunction<_CreateShutdownCallback>> _createShutdownCallbackOf(
  File library,
) =>
    DynamicLibrary.open(library.path).lookup('frb_create_shutdown_callback');

/// Counts one more isolate in [library] and out again, as its shutdown would.
/// That leaves the no-op installed exactly when no other isolate is counted.
void _countOneMoreIsolateInAndOut(File library) {
  final create =
      _createShutdownCallbackOf(library).asFunction<_CreateShutdownCallback>();
  create().asFunction<void Function(Pointer<Void>)>()(nullptr);
}

/// An answer that was dropped never arrives, so any limit far above a call
/// will do.
Future<String> _answer(Future<int> call) => call
    .then((sum) => '$sum')
    .timeout(const Duration(seconds: 10), onTimeout: () => 'no answer');

/// Runs an isolate that initializes only the second library, as a worker of
/// that package would. Its result arrives as it exits, once its shutdown
/// watcher has counted it out.
Future<int> _addInWorkerUsingOnly(String secondLibrary) =>
    Isolate.run(() async {
      await second.RustLib.init(
        externalLibrary: ExternalLibrary.open(secondLibrary),
      );
      return second_api.add(a: 1, b: 2);
    });
