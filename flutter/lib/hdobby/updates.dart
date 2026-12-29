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
import 'android_update.dart';

const _releases = 'https://github.com/Hangeulkim/HdobbyDesk/releases/latest';
const _build = 2161;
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

Future<void> _check({BuildContext? manual}) async {
  if (manual == null &&
      (_mode() == UpdateMode.off || globalKey.currentContext == null)) return;
  final client = HttpClient()..connectionTimeout = const Duration(seconds: 12);
  _client = client;
  bool active() =>
      identical(client, _client) &&
      (manual != null ? manual.mounted : _mode() != UpdateMode.off);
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
    if (Platform.isAndroid && info.packageName == 'com.hdobby.hdobbydesk') {
      await _androidUpdate(client, info, current, active, manual);
      return;
    }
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
    if (manual != null && manual.mounted && active()) {
      ScaffoldMessenger.maybeOf(manual)?.showSnackBar(SnackBar(
          content: Text(Platform.localeName.startsWith('ko')
              ? '업데이트 확인 또는 파일 검증에 실패했습니다.'
              : 'Could not check or verify the update.')));
    }
    debugPrint('Update check stopped (${e.runtimeType})');
  } finally {
    client.close(force: true);
    if (identical(client, _client)) _client = null;
  }
}

String _androidChannel(PackageInfo info) =>
    info.packageName == 'com.hdobby.hdobbydesk.pqpreview'
        ? 'android-pq'
        : 'android';

Future<void> cleanupAndroidUpdates() async {
  try {
    final info = await PackageInfo.fromPlatform();
    final cache = AndroidUpdateCache(
        await getTemporaryDirectory(), _androidChannel(info));
    await cache.removeInstalled(int.parse(info.buildNumber));
  } catch (e) {
    debugPrint('Android update cleanup deferred (${e.runtimeType})');
  }
}

Future<void> checkAndroidUpdateNow(BuildContext context) async {
  _timer?.cancel();
  if (_client != null) return;
  await _check(manual: context);
}

Future<void> _androidUpdate(HttpClient client, PackageInfo info, int current,
    bool Function() active, BuildContext? manual) async {
  final ko = Platform.localeName.startsWith('ko');
  BuildContext? context() => manual ?? globalKey.currentState?.overlay?.context;
  void status(String text) {
    final ctx = context();
    if (ctx == null || !ctx.mounted || !active()) return;
    ScaffoldMessenger.maybeOf(ctx)
      ?..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(text)));
  }

  final cache =
      AndroidUpdateCache(await getTemporaryDirectory(), _androidChannel(info));
  final update = await MobileRelease.find(client, current);
  if (!active()) return;
  if (update == null) {
    if (manual != null)
      status(ko ? '사용 가능한 새 버전이 없습니다.' : 'No update available.');
    return;
  }
  bool idle() =>
      active() &&
      gFFI.serverModel.clients.isEmpty &&
      !gFFI.serverModel.isStart &&
      (manual != null
          ? manual.mounted && ModalRoute.of(manual)?.isCurrent == true
          : globalKey.currentState?.canPop() == false);
  if (!idle()) {
    if (manual != null)
      status(ko
          ? '원격 연결과 화면 공유를 종료한 후 다시 시도하세요.'
          : 'End the session and screen sharing before updating.');
    return;
  }
  final build = update.build;
  if (manual != null || _mode() != UpdateMode.install) {
    final ctx = context();
    if (ctx == null || !ctx.mounted) return;
    final accepted = await showDialog<bool>(
      context: ctx,
      builder: (ctx) => AlertDialog(
        title:
            Text(ko ? 'HdobbyDesk $build 업데이트' : 'Update to HdobbyDesk $build'),
        content: Text(ko
            ? '앱에서 다운로드한 뒤 Android 설치 화면을 엽니다. 설치 후 앱을 다시 열면 받은 APK가 자동으로 삭제됩니다.'
            : 'Download and open the Android installer. The APK is removed when the updated app opens.'),
        actions: [
          TextButton(
              onPressed: () => Navigator.pop(ctx, false),
              child: Text(ko ? '나중에' : 'Later')),
          TextButton(
              onPressed: () => Navigator.pop(ctx, true),
              child: Text(ko ? '다운로드 및 설치' : 'Download and install')),
        ],
      ),
    );
    if (accepted != true || !idle()) return;
  }
  status(ko ? '업데이트를 준비하는 중입니다.' : 'Preparing update…');
  final file = await cache.prepare(update,
      () => MobileRelease.fetch(client, MobileRelease(build).apk), idle);
  if (!idle()) return;
  final opened = await const MethodChannel('mChannel')
      .invokeMethod<bool>('install_signed_update', file.path);
  if (opened != true)
    status(ko
        ? '설치 화면을 열지 못했습니다. 이 앱의 출처를 알 수 없는 앱 설치 권한을 확인하세요.'
        : 'Cannot open installer. Check permission to install unknown apps.');
}
