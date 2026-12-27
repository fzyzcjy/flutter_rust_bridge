// ignore_for_file: avoid_print

import 'dart:io' show File;

import 'package:args/command_runner.dart';
import 'package:build_cli_annotations/build_cli_annotations.dart';
import 'package:flutter_rust_bridge_internal/src/makefile_dart/consts.dart';
import 'package:flutter_rust_bridge_internal/src/makefile_dart/misc.dart';
import 'package:flutter_rust_bridge_internal/src/makefile_dart/release.dart';
import 'package:flutter_rust_bridge_internal/src/utils/execute_process.dart';
import 'package:flutter_rust_bridge_internal/src/utils/makefile_dart_infra.dart';
import 'package:flutter_rust_bridge_internal/src/utils/misc_utils.dart';
import 'package:yaml/yaml.dart';

part 'lint.g.dart';

List<Command<void>> createCommands() {
  return [
    SimpleConfigCommand(
      'lint',
      lint,
      _$populateLintConfigParser,
      _$parseLintConfigResult,
    ),
    SimpleConfigCommand(
      'lint-rust',
      lintRust,
      _$populateLintConfigParser,
      _$parseLintConfigResult,
    ),
    SimpleConfigCommand(
      'lint-dart',
      lintDart,
      _$populateLintConfigParser,
      _$parseLintConfigResult,
    ),
    SimpleCommand('lint-rust-feature-flag', lintRustFeatureFlag),
    SimpleCommand('lint-rust-web-panic-unwind', lintRustWebPanicUnwind),
    SimpleCommand('lint-dart-ffigen', lintDartFfigen),
  ];
}

@CliOptions()
class LintConfig {
  @CliOption(defaultsTo: false)
  final bool fix;

  const LintConfig({required this.fix});
}

Future<void> lint(LintConfig config) async {
  await lintRust(config);
  await lintDart(config);
}

Future<void> lintRust(LintConfig config) async {
  await lintRustFormat(config);
  await lintRustClippy(config);
}

Future<void> lintRustFormat(LintConfig config) async {
  for (final package in kRustPackages) {
    await exec(
      'cargo +$kPinnedRustfmtNightly fmt ${config.fix ? "" : "--check"}',
      relativePwd: package,
    );
  }
}

Future<void> lintRustClippy(LintConfig config) async {
  for (final package in kRustPackages) {
    final feature = getRustFeaturesOfPackage(package);
    if (config.fix) {
      await exec(
        'cargo fix ${feature != null ? "--features $feature" : ""} --allow-dirty --allow-staged',
        relativePwd: package,
      );
    }
    await exec(
      'cargo clippy ${feature != null ? "--features $feature" : ""} ${config.fix ? "--fix --allow-dirty --allow-staged" : ""} -- -D warnings',
      relativePwd: package,
    );
  }

  for (final package in kRustPackagesAllowWeb) {
    final feature = getRustFeaturesOfPackage(package);
    await exec(
      'cargo clippy ${feature != null ? "--features $feature" : ""} --target wasm32-unknown-unknown ${config.fix ? "--fix --allow-dirty --allow-staged" : ""} -- -D warnings',
      relativePwd: package,
    );
  }
}

Future<void> lintDart(LintConfig config) async {
  await lintDartFfigen();
  await lintDartVersion();
  await lintDartFormat(config);
  await lintDartAnalyze(config);
  await lintDartPana(config);
}

/// pure_dart_pde does *NOT* run ffigen, but use our codegen to directly generate.
/// this lint ensures what we generate is *EQUAL* to what ffigen generates.
Future<void> lintDartFfigen() async {
  String readInterestText(String name) {
    final path =
        '${exec.pwd}frb_example/$name/lib/src/rust/frb_generated.io.dart';
    final text = File(path).readAsStringSync();

    const startPattern = 'class RustLibWire implements BaseWire {';
    final start = text.indexOf(startPattern) + startPattern.length - 1;
    return text.substring(start + 1, findMatchingBracket(text, start));
  }

  final textMatcherChunks = readInterestText('pure_dart')
      .split('\n\n')
      .where((chunk) => chunk.trim().isNotEmpty)
      .map(normalizeFfigenLintText)
      .toSet();
  final textActual = readInterestText('pure_dart_pde');

  final actualChunks = textActual.split('\n\n');
  for (final actualChunk in actualChunks) {
    if (actualChunk.trim().isEmpty) continue;
    final modifiedActualChunk = normalizeFfigenLintText(
      actualChunk.replaceAll(
        'frbgen_frb_example_pure_dart_pde',
        'frbgen_frb_example_pure_dart',
      ),
    );
    if (!textMatcherChunks.contains(modifiedActualChunk)) {
      throw Exception('Fail to find chunk (`$modifiedActualChunk`)');
    }
  }

  print('lintDartFfigen find all chunks and succeed');
}

String normalizeFfigenLintText(String text) {
  final withoutTrailingCommas = text.replaceAllMapped(
    RegExp(r',\s*([)\]\}])'),
    (match) => match.group(1)!,
  );
  final normalizedFunctionTypes = withoutTrailingCommas.replaceAll(
    RegExp(r'\s+Function(?=\()'),
    'Function',
  );
  return normalizedFunctionTypes.replaceAll(RegExp(r'\s+'), '');
}

Future<void> lintDartVersion() async {
  final path = FrbDartCodeVersionInfo.kPath;
  final actualText = File(path).readAsStringSync();
  final version =
      loadYaml(
            File('${exec.pwd}frb_dart/pubspec.yaml').readAsStringSync(),
          )['version']!
          as String;
  final matcher = FrbDartCodeVersionInfo.createCode(version);
  if (!actualText.contains(matcher)) {
    throw Exception('$path should contain $matcher');
  }
}

Future<void> lintDartFormat(LintConfig config) async {
  for (final package in kDartPackages) {
    await runPubGetIfNotRunYet(package);
    await exec(
      'dart format ${config.fix ? "" : "--set-exit-if-changed"} .',
      relativePwd: package,
    );
  }
}

Future<void> lintDartAnalyze(LintConfig config) async {
  for (final package in kDartPackages) {
    await runPubGetIfNotRunYet(package);
    await exec(
      'dart ${config.fix ? "fix --apply" : "analyze --fatal-infos"}',
      relativePwd: package,
    );
  }
}

Future<void> lintDartPana(LintConfig config) async {
  await exec('flutter pub global activate pana');
  for (final package in kDartPublishedPackages) {
    final exitCodeThreshold = kDartPanaExitCodeThresholdByPackage[package]!;
    await exec(
      'dart pub global run pana '
      '--no-warning '
      '--exit-code-threshold $exitCodeThreshold',
      relativePwd: package,
    );
  }
}

Future<void> lintRustFeatureFlag() async {
  const package = 'frb_rust';
  for (final extra in ['', '--target wasm32-unknown-unknown']) {
    await exec(
      'cargo hack check --each-feature --no-dev-deps $extra',
      relativePwd: package,
    );
  }
}

/// A web build with `-C panic=unwind` must compile. Under it, wasm-bindgen
/// (0.2.119 and later) requires closures and exported functions' arguments to
/// be `UnwindSafe`, which the lockfile's older wasm-bindgen does not check, so
/// this checks against newer releases and restores the lockfile afterwards.
Future<void> lintRustWebPanicUnwind() async {
  const package = 'frb_rust';
  // In this order: each release pins the ones before it exactly
  const versions = {
    'wasm-bindgen': '0.2.130',
    'js-sys': '0.3.107',
    'web-sys': '0.3.107',
    'wasm-bindgen-futures': '0.4.80',
  };

  final lockFile = File('${exec.pwd}Cargo.lock');
  final lockContents = lockFile.readAsStringSync();
  try {
    for (final MapEntry(key: name, value: version) in versions.entries) {
      await exec(
        'cargo update -p $name --precise $version',
        relativePwd: package,
      );
    }
    await exec(
      'cargo check --target wasm32-unknown-unknown',
      relativePwd: package,
      extraEnv: {'RUSTFLAGS': '-C panic=unwind'},
    );
  } finally {
    lockFile.writeAsStringSync(lockContents);
  }
}
