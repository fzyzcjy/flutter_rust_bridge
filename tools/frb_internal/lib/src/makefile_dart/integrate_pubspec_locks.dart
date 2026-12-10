import 'dart:io';

import 'package:path/path.dart' as path;

void preserveIntegratePubspecLocks({
  required String originalPackageDir,
  required String generatedPackageDir,
}) {
  // Regenerating a scaffold should not upgrade its dependencies whenever pub.dev
  // publishes a release. Pub get still updates locks if the new pubspec requires it.
  for (final relativeDir in ['', 'example']) {
    final originalLock = File(
      path.join(originalPackageDir, relativeDir, 'pubspec.lock'),
    );
    final generatedDir = path.join(generatedPackageDir, relativeDir);
    if (originalLock.existsSync() &&
        File(path.join(generatedDir, 'pubspec.yaml')).existsSync()) {
      originalLock.copySync(path.join(generatedDir, 'pubspec.lock'));
    }
  }
}
