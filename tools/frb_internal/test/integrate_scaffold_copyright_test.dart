import 'dart:io';

import 'package:flutter_rust_bridge_internal/src/makefile_dart/integrate_scaffold_copyright.dart';
import 'package:path/path.dart' as path;
import 'package:test/test.dart';

void main() {
  late Directory temp;
  late String original;
  late String generated;
  const macos = 'macos/Runner/Configs/AppInfo.xcconfig';
  const windows = 'windows/runner/Runner.rc';

  setUp(() {
    temp = Directory.systemTemp.createTempSync('frb-scaffold-copyright-');
    original = path.join(temp.path, 'original');
    generated = path.join(temp.path, 'generated');
  });
  tearDown(() => temp.deleteSync(recursive: true));

  void write(String root, String relative, String text) {
    final file = File(path.join(root, relative));
    file.parent.createSync(recursive: true);
    file.writeAsStringSync(text);
  }

  String read(String relative) =>
      File(path.join(generated, relative)).readAsStringSync();

  void preserve() => preserveIntegrateScaffoldCopyrightYears(
    originalPackageDir: original,
    generatedPackageDir: generated,
  );

  String macText(int year) =>
      'PRODUCT_NAME = sample\n'
      'PRODUCT_COPYRIGHT = Copyright \u00a9 $year com.example. All rights reserved.\n';
  String windowsText(int year) =>
      '            VALUE "LegalCopyright", "Copyright (C) $year com.example. All rights reserved." "\\0"\n';

  test('preserves original app and plugin example years across rollover', () {
    for (final relative in ['', 'example']) {
      write(original, path.join(relative, macos), macText(2026));
      write(original, path.join(relative, windows), windowsText(2026));
      write(generated, path.join(relative, macos), macText(2027));
      write(generated, path.join(relative, windows), windowsText(2027));
    }

    preserve();

    for (final relative in ['', 'example']) {
      expect(read(path.join(relative, macos)), macText(2026));
      expect(read(path.join(relative, windows)), windowsText(2026));
    }
    preserve();
    // Also converge in years beyond the original CI failure.
    write(generated, macos, macText(2030));
    preserve();
    expect(read(macos), macText(2026));
  });

  test('retains changes to the owner, product name, and other years', () {
    write(original, macos, macText(2026));
    final freshMac = macText(2027)
        .replaceAll('sample', 'new_product')
        .replaceAll('com.example', 'org.changed');
    write(generated, macos, '$freshMac// Another date: 2027\n');
    write(original, windows, windowsText(2026));
    final freshWindows = windowsText(2027)
        .replaceAll('com.example', 'org.changed');
    write(generated, windows, '${freshWindows}FILEVERSION 2027,1,0,0\n');

    preserve();

    expect(
      read(macos),
      '${freshMac.replaceFirst('Copyright \u00a9 2027', 'Copyright \u00a9 2026')}'
      '// Another date: 2027\n',
    );
    expect(
      read(windows),
      '${freshWindows.replaceFirst('Copyright (C) 2027', 'Copyright (C) 2026')}'
      'FILEVERSION 2027,1,0,0\n',
    );
  });

  test('keeps fresh years without an original field or original file', () {
    write(original, macos, '// No copyright field\n');
    write(generated, macos, macText(2027));
    write(generated, windows, windowsText(2027));

    preserve();

    expect(read(macos), macText(2027));
    expect(read(windows), windowsText(2027));
  });

  test('does not restore removed files or removed copyright fields', () {
    write(original, macos, macText(2026));
    write(generated, macos, 'PRODUCT_NAME = new_product\n');
    write(original, windows, windowsText(2026));

    preserve();

    expect(read(macos), 'PRODUCT_NAME = new_product\n');
    expect(File(path.join(generated, windows)).existsSync(), isFalse);
  });

  test('preserves CRLF bytes except for the copyright year', () {
    write(original, macos, macText(2026));
    write(original, windows, windowsText(2026));
    write(generated, macos, macText(2027).replaceAll('\n', '\r\n'));
    write(generated, windows, windowsText(2027).replaceAll('\n', '\r\n'));

    preserve();

    expect(read(macos), macText(2026).replaceAll('\n', '\r\n'));
    expect(read(windows), windowsText(2026).replaceAll('\n', '\r\n'));
  });

  test('does not touch other paths or lookalike copyright fields', () {
    const unrelated = 'other/Runner.rc';
    write(original, unrelated, windowsText(2026));
    write(generated, unrelated, windowsText(2027));
    write(original, macos, macText(2026));
    final lookalike = macText(2027)
        .replaceAll('PRODUCT_COPYRIGHT', 'OTHER_COPYRIGHT');
    write(generated, macos, lookalike);

    preserve();

    expect(read(unrelated), windowsText(2027));
    expect(read(macos), lookalike);
  });
}
