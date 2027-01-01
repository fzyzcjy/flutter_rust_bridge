import 'dart:io';

import 'package:path/path.dart' as path;

/// Keep the project's existing copyright year when refreshing Flutter scaffolds.
/// Flutter uses the wall-clock year, which otherwise makes identical generation
/// inputs produce a diff every January. Only the year in these two scaffold
/// fields is preserved; all other generated content remains subject to diffing.
void preserveIntegrateScaffoldCopyrightYears({
  required String originalPackageDir,
  required String generatedPackageDir,
}) {
  final fields = {
    'macos/Runner/Configs/AppInfo.xcconfig': RegExp(
      r'^(PRODUCT_COPYRIGHT = Copyright \u00a9 )([0-9]{4})(?= )',
      multiLine: true,
    ),
    'windows/runner/Runner.rc': RegExp(
      r'^([ \t]*VALUE "LegalCopyright", "Copyright \(C\) )([0-9]{4})(?= )',
      multiLine: true,
    ),
  };

  for (final relativeDir in ['', 'example']) {
    for (final entry in fields.entries) {
      final original = File(
        path.join(originalPackageDir, relativeDir, entry.key),
      );
      final generated = File(
        path.join(generatedPackageDir, relativeDir, entry.key),
      );
      if (!original.existsSync() || !generated.existsSync()) continue;
      final originalMatch = entry.value.firstMatch(original.readAsStringSync());
      if (originalMatch == null) continue;
      final text = generated.readAsStringSync();
      final updated = text.replaceAllMapped(
        entry.value,
        (match) => '${match[1]}${originalMatch[2]}',
      );
      if (updated != text) generated.writeAsStringSync(updated);
    }
  }
}
