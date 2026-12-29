import 'dart:convert';
import 'dart:io';
import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_hbb/hdobby/android_update.dart';

import 'package:flutter_hbb/hdobby/release_manifest.dart';

class _Fixture implements VerifiedRelease {
  @override
  final int build = 8;
  @override
  final String digest;
  _Fixture(this.digest);
}

void main() {
  late Directory temp;
  late AndroidUpdateCache cache;
  setUp(() async {
    temp = await Directory.systemTemp.createTemp('hdobby-update-test-');
    cache = AndroidUpdateCache(temp, 'android');
  });
  tearDown(() async {
    await temp.delete(recursive: true);
  });

  test(
      'release discovery ignores drafts, other platforms and incomplete uploads',
      () {
    Map entry(int n, {bool draft = false, String state = 'uploaded'}) => {
          'tag_name': 'mobile-$n',
          'draft': draft,
          'assets': [
            {'name': 'android.update', 'state': state},
            {'name': 'HdobbyDesk-Android-arm64-$n.apk', 'state': 'uploaded'},
          ]
        };
    final index = jsonEncode([
      entry(4, draft: true),
      entry(3, state: 'new'),
      entry(2),
      entry(1),
      {...entry(8), 'tag_name': 'portable-windows-8'}
    ]);
    expect(MobileRelease.newest(index, 1)?.build, 2);
    expect(MobileRelease.newest(index, 2), isNull);
  });

  test('only installed APKs in owned release directories are removed',
      () async {
    final owned = Directory('${cache.root.path}/release-fixture');
    await owned.create(recursive: true);
    final keep = [
      'android-8.apk',
      'android-pq-5.apk',
      'notes.txt',
      'android-6.apk.part',
      'peers.toml'
    ];
    for (final name in [...keep, 'android-6.apk', 'android-7.apk']) {
      await File('${owned.path}/$name').writeAsString('fixture');
    }
    final outside =
        await File('${temp.path}/android-6.apk').writeAsString('outside');
    final other =
        await File('${cache.root.path}/android-6.apk').writeAsString('outside');
    await cache.removeInstalled(7);
    expect(owned.listSync().map((f) => f.uri.pathSegments.last),
        unorderedEquals(keep));
    expect(outside.existsSync() && other.existsSync(), isTrue);
  });

  final bytes = utf8.encode('offline test');
  final release = _Fixture(sha256.convert(bytes).toString());
  test('cancelled installer keeps verified APK until a successful update',
      () async {
    final file = await cache.prepare(
        release, () async => Stream.value(bytes), () => true);
    await cache.removeInstalled(7);
    final reused = await cache.prepare(release,
        () async => throw StateError('unexpected download'), () => true);
    expect(reused.path, file.path);
    await cache.removeInstalled(8);
    await cache.removeInstalled(8);
    expect(file.existsSync(), isFalse);
    expect(file.parent.existsSync(), isFalse);
  });

  test('bad hash and interrupted downloads leave no partial package', () async {
    for (final active in [true, false]) {
      await expectLater(
          cache.prepare(release, () async => Stream.value([0]), () => active),
          throwsA(anything));
      expect(cache.root.listSync(), isEmpty);
    }
  });

  test('links never redirect cleanup outside the cache', () async {
    final other = await Directory('${temp.path}/other').create();
    final file =
        await File('${other.path}/android-6.apk').writeAsString('other');
    await cache.root.create();
    final link = Link('${cache.root.path}/release-linked');
    if (Platform.isWindows) {
      // Directory junctions work without developer mode or admin rights.
      final result = await Process.run('powershell.exe', [
        '-NoProfile',
        '-NonInteractive',
        '-Command',
        r'New-Item -ItemType Junction -Path $env:FIXTURE_LINK -Target $env:FIXTURE_TARGET -ErrorAction Stop'
      ], environment: {
        'FIXTURE_LINK': link.path,
        'FIXTURE_TARGET': other.path
      });
      expect(result.exitCode, 0, reason: result.stderr.toString());
    } else {
      await link.create(other.path);
    }
    try {
      await cache.removeInstalled(7);
      expect(file.existsSync(), isTrue);
    } finally {
      await link.delete();
    }
  });
}
