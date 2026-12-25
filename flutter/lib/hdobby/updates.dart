import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'package:crypto/crypto.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:package_info_plus/package_info_plus.dart';
import 'package:path_provider/path_provider.dart';
import 'package:url_launcher/url_launcher.dart';
import '../common.dart';
import '../consts.dart';
import 'release_manifest.dart';

const _releases = 'https://github.com/Hangeulkim/HdobbyDesk/releases/latest';
const _build = 2153;
HttpClient? _client;
Timer? _timer;

UpdateMode _mode() => updateMode(
    mainGetLocalBoolOptionSync(kOptionEnableCheckUpdate),
    mainGetLocalBoolOptionSync(kOptionAllowAutoUpdate));

void scheduleReleaseCheck() {
  _timer?.cancel();
  _client?.close(force: true);
  _client = null;
  if (_mode() == UpdateMode.off) return;
  _timer = Timer(const Duration(seconds: 6), _check);
}

Future<HttpClientResponse> _get(HttpClient client, String asset) async {
  final request = await client.getUrl(Uri.parse('$_releases/download/$asset'));
  final response = await request.close().timeout(const Duration(seconds: 20));
  if (response.statusCode != 200) throw const HttpException('No release');
  return response;
}

Future<void> _check() async {
  if (_mode() == UpdateMode.off || globalKey.currentContext == null) return;
  final client = HttpClient()..connectionTimeout = const Duration(seconds: 12);
  _client = client;
  bool active() => identical(client, _client) && _mode() != UpdateMode.off;
  bool install() =>
      active() &&
      _mode() == UpdateMode.install &&
      gFFI.serverModel.clients.isEmpty &&
      !(Platform.isAndroid && gFFI.serverModel.isStart) &&
      globalKey.currentState?.canPop() == false;
  try {
    final info = await PackageInfo.fromPlatform();
    final channel = Platform.isAndroid
        ? (info.packageName == 'com.hdobby.hdobbydesk.pqpreview'
            ? 'android-pq'
            : 'android')
        : Platform.isWindows
            ? 'windows'
            : 'macos';
    final current = Platform.isAndroid ? int.parse(info.buildNumber) : _build;
    if (!active()) return;
    final response = await _get(client, '$channel.update');
    final bytes = <int>[];
    await for (final chunk in response.timeout(const Duration(seconds: 10))) {
      if (!active() || bytes.length + chunk.length > 2048) return;
      bytes.addAll(chunk);
    }
    final release =
        VerifiedRelease.parse(ascii.decode(bytes), channel, current);
    if (release == null || !active()) return;
    if (install()) {
      final ext = Platform.isAndroid
          ? 'apk'
          : Platform.isWindows
              ? 'exe'
              : 'pkg';
      final name = '$channel-${release.build}.$ext';
      final base =
          Directory('${(await getTemporaryDirectory()).path}/hdobby-releases');
      await base.create(recursive: true);
      final dir = await base.createTemp('release-');
      final file = File('${dir.path}${Platform.pathSeparator}$name');
      bool handedOff = false;
      try {
        if (!install()) return;
        final stream = await _get(client, name);
        int count = 0;
        final sink = file.openWrite();
        try {
          await sink.addStream(
              stream.timeout(const Duration(seconds: 30)).map((chunk) {
            count += chunk.length;
            if (!install() || count > 512 * 1024 * 1024)
              throw const HttpException('Cancelled');
            return chunk;
          }));
        } finally {
          await sink.close();
        }
        if ((await sha256.bind(file.openRead()).first).toString() !=
                release.digest ||
            !install()) return;
        if (Platform.isAndroid) {
          handedOff = await const MethodChannel('mChannel')
                  .invokeMethod<bool>('install_signed_update', file.path) ??
              false;
        } else if (Platform.isWindows) {
          await Process.start(file.path, ['--silent-install'],
              mode: ProcessStartMode.detached);
          handedOff = true;
        } else {
          handedOff =
              (await Process.run('/usr/bin/open', [file.path])).exitCode == 0;
        }
        if (handedOff) return;
      } finally {
        if (!handedOff && await file.exists()) await file.delete();
        if (!handedOff && await dir.exists()) await dir.delete();
      }
    }
    final context = globalKey.currentState?.overlay?.context;
    if (!active() || context == null) return;
    final ko = Platform.localeName.startsWith('ko');
    final open = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(ko ? '새 버전이 있습니다' : 'Update available'),
        content: Text('HdobbyDesk $channel · ${release.build}'),
        actions: [
          TextButton(
              onPressed: () => Navigator.pop(context, false),
              child: Text(ko ? '나중에' : 'Later')),
          TextButton(
              onPressed: () => Navigator.pop(context, true),
              child: Text(ko ? '릴리스 보기' : 'View release')),
        ],
      ),
    );
    if (open == true && active()) await launchUrl(Uri.parse(_releases));
  } catch (e) {
    debugPrint('Update check stopped (${e.runtimeType})');
  } finally {
    client.close(force: true);
    if (identical(client, _client)) _client = null;
  }
}
