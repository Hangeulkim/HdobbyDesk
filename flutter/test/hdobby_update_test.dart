import 'dart:io';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_hbb/hdobby/release_manifest.dart';

void main() {
  test('no checks overrides a saved automatic install preference', () {
    expect(updateMode(false, true), UpdateMode.off);
    expect(updateMode(false, false), UpdateMode.off);
    expect(updateMode(true, false), UpdateMode.notify);
    expect(updateMode(true, true), UpdateMode.install);
  });
  test('unsigned or oversized releases are ignored', () {
    expect(VerifiedRelease.parse('hdobby-v1 windows 10000 ${'0' * 64}\n', 'windows', 1), isNull);
    expect(VerifiedRelease.parse('a' * 2049, 'windows', 1), isNull);
  });
  final path = Platform.environment['HDOBBY_SIGNED_FIXTURE'];
  if (path != null) {
    test('verify a local signed release and reject replay or alterations', () {
      final data = File(path).readAsStringSync();
      final header = data.split('\n').first.split(' ');
      final channel = header[1];
      final version = int.parse(header[2]);
      expect(VerifiedRelease.parse(data, channel, version - 1)?.digest, header[3]);
      expect(VerifiedRelease.parse(data, channel, version), isNull);
      expect(VerifiedRelease.parse(data, 'wrong', 1), isNull);
      expect(VerifiedRelease.parse(data.replaceFirst(header[3], 'f' * 64), channel, 1), isNull);
      expect(VerifiedRelease.parse(data.replaceFirst('hdobby-v1', 'hdobby-v2'), channel, 1), isNull);
    });
  }
}
