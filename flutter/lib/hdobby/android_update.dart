import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:flutter/foundation.dart';
import 'package:path/path.dart' as p;
import 'release_manifest.dart';

const _repo = 'Hangeulkim/HdobbyDesk';
const _limit = 512 * 1024 * 1024;

class MobileRelease {
  final int build;
  const MobileRelease(this.build);
  Uri asset(String name) =>
      Uri.https('github.com', '/$_repo/releases/download/mobile-$build/$name');
  Uri get apk => asset('HdobbyDesk-Android-arm64-$build.apk');

  // GitHub provides discovery only. Never use URLs supplied by the index.
  static MobileRelease? newest(String index, int installed) {
    final releases = jsonDecode(index);
    if (releases is! List) throw const FormatException('Expected releases');
    var newest = installed;
    for (final item in releases.whereType<Map>()) {
      if (item['draft'] != false || item['assets'] is! List) continue;
      final match = RegExp(r'^mobile-([1-9][0-9]{0,9})$')
          .firstMatch(item['tag_name'].toString());
      if (match == null) continue;
      final build = int.parse(match[1]!);
      if (build <= newest || build > 2147483647) continue;
      final files = (item['assets'] as List)
          .whereType<Map>()
          .where((entry) => entry['state'] == 'uploaded')
          .map((entry) => entry['name'])
          .toSet();
      if (files.contains('android.update') &&
          files.contains('HdobbyDesk-Android-arm64-$build.apk')) newest = build;
    }
    return newest == installed ? null : MobileRelease(newest);
  }

  static Future<VerifiedRelease?> find(HttpClient client, int current) async {
    Future<List<int>> read(Uri uri, int maxBytes) async {
      final response = await fetch(client, uri);
      final bytes = <int>[];
      await for (final chunk in response.timeout(const Duration(seconds: 20))) {
        if (bytes.length + chunk.length > maxBytes)
          throw const FormatException('Oversized update metadata');
        bytes.addAll(chunk);
      }
      return bytes;
    }

    final url = Uri.https(
        'api.github.com', '/repos/$_repo/releases', {'per_page': '30'});
    final candidate =
        newest(utf8.decode(await read(url, 2 * 1024 * 1024)), current);
    if (candidate == null) return null;
    final raw = await read(candidate.asset('android.update'), 2048);
    final release =
        VerifiedRelease.parse(ascii.decode(raw), 'android', current);
    if (release == null || release.build != candidate.build)
      throw const FormatException('Invalid Android release signature');
    return release;
  }

  static Future<HttpClientResponse> fetch(HttpClient client, Uri uri) async {
    final request = await client.getUrl(uri);
    final response = await request.close().timeout(const Duration(seconds: 20));
    if (response.statusCode != 200)
      throw const HttpException('Release unavailable');
    return response;
  }
}

// Only manage the two-level cache layout created by our updater.
// Never follow links or recursively delete a directory.
class AndroidUpdateCache {
  final Directory root;
  final String channel;
  AndroidUpdateCache(Directory cache, this.channel)
      : root = Directory(p.join(cache.path, 'hdobby-releases')) {
    if (channel != 'android' && channel != 'android-pq')
      throw ArgumentError.value(channel);
  }

  Future<bool> _directory(Directory dir) async =>
      await FileSystemEntity.type(dir.path, followLinks: false) ==
      FileSystemEntityType.directory;

  Stream<({File file, int build})> _files() async* {
    if (!await _directory(root)) return;
    final name = RegExp('^$channel-([1-9][0-9]{0,9})' r'\.apk$');
    await for (final dir in root.list(followLinks: false)) {
      if (dir is! Directory ||
          !RegExp(r'^release-[a-zA-Z0-9_-]+$').hasMatch(p.basename(dir.path)))
        continue;
      try {
        await for (final file in dir.list(followLinks: false)) {
          if (file is! File) continue;
          final match = name.firstMatch(p.basename(file.path));
          if (match != null) yield (file: file, build: int.parse(match[1]!));
        }
      } on FileSystemException {
        debugPrint('Android update directory unavailable');
      }
    }
  }

  Future<void> _remove(File file) async {
    if (await file.exists()) await file.delete();
    final dir = file.parent;
    if (await dir.list(followLinks: false).isEmpty) await dir.delete();
  }

  Future<void> removeInstalled(int installed) async {
    if (installed < 1) return;
    await for (final item in _files()) {
      if (item.build > installed) continue;
      try {
        await _remove(item.file);
      } on FileSystemException {
        debugPrint('Update cleanup deferred to next startup');
      }
    }
  }

  Future<bool> _verified(File file, String digest) async =>
      await file.length() <= _limit &&
      (await sha256.bind(file.openRead()).first).toString() == digest;

  Future<File> prepare(
      VerifiedRelease release,
      Future<Stream<List<int>>> Function() download,
      bool Function() active) async {
    // Android may still read the APK after the installer opens.
    final build = release.build;
    await for (final item in _files()) {
      if (item.build == build && await _verified(item.file, release.digest))
        return item.file;
    }
    await root.create(recursive: true);
    if (!await _directory(root))
      throw const FileSystemException('Invalid cache');
    final dir = await root.createTemp('release-');
    final file = File(p.join(dir.path, '$channel-$build.apk'));
    var complete = false;
    try {
      final stream = await download();
      var total = 0;
      final sink = file.openWrite();
      try {
        await sink
            .addStream(stream.timeout(const Duration(seconds: 30)).map((chunk) {
          total += chunk.length;
          if (!active() || total > _limit)
            throw const HttpException('Cancelled');
          return chunk;
        }));
      } finally {
        await sink.close();
      }
      if (!active() || !await _verified(file, release.digest))
        throw const FormatException('Invalid Android download');
      complete = true;
      return file;
    } finally {
      if (!complete) await _remove(file);
    }
  }
}
