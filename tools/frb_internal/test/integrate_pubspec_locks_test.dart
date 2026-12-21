import 'dart:io';

import 'package:flutter_rust_bridge_internal/src/makefile_dart/integrate_pubspec_locks.dart';
import 'package:path/path.dart' as path;
import 'package:test/test.dart';

void main() {
  late Directory temp;
  late String original;
  late String generated;

  setUp(() {
    temp = Directory.systemTemp.createTempSync('frb-integrate-locks-');
    original = path.join(temp.path, 'original');
    generated = path.join(temp.path, 'generated');
  });
  tearDown(() => temp.deleteSync(recursive: true));

  void write(String root, String relative, String text) {
    final file = File(path.join(root, relative));
    file.parent.createSync(recursive: true);
    file.writeAsStringSync(text);
  }

  test('preserves app and plugin example locks over fresh resolutions', () {
    for (final relative in ['', 'example']) {
      write(original, path.join(relative, 'pubspec.lock'), 'locked $relative');
      write(generated, path.join(relative, 'pubspec.yaml'), 'name: sample');
      write(generated, path.join(relative, 'pubspec.lock'), 'fresh');
    }

    preserveIntegratePubspecLocks(
      originalPackageDir: original,
      generatedPackageDir: generated,
    );

    for (final relative in ['', 'example']) {
      expect(
        File(path.join(generated, relative, 'pubspec.lock')).readAsStringSync(),
        'locked $relative',
      );
    }
  });

  test('keeps fresh locks when there is no previous package', () {
    write(generated, 'pubspec.yaml', 'name: sample');
    write(generated, 'pubspec.lock', 'fresh');

    preserveIntegratePubspecLocks(
      originalPackageDir: original,
      generatedPackageDir: generated,
    );

    expect(
      File(path.join(generated, 'pubspec.lock')).readAsStringSync(),
      'fresh',
    );
  });

  test('does not resurrect a removed example or copy CargoKit locks', () {
    write(original, 'example/pubspec.lock', 'old example');
    write(original, 'cargokit/build_tool/pubspec.lock', 'old cargokit');
    write(generated, 'cargokit/build_tool/pubspec.yaml', 'name: build_tool');
    write(generated, 'cargokit/build_tool/pubspec.lock', 'fresh cargokit');

    preserveIntegratePubspecLocks(
      originalPackageDir: original,
      generatedPackageDir: generated,
    );

    expect(Directory(path.join(generated, 'example')).existsSync(), isFalse);
    expect(
      File(path.join(generated, 'cargokit/build_tool/pubspec.lock'))
          .readAsStringSync(),
      'fresh cargokit',
    );
  });
}
