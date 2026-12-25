import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../common.dart';
import '../models/platform_model.dart';
import 'portable_settings.dart';

String get transferTitle =>
    Platform.localeName.startsWith('ko') ? '설정 복사 및 가져오기' : 'Transfer settings';

Future<Map<String, String>> _read() async => {
      for (final key in portableServer) key: await bind.mainGetOption(key: key),
      for (final key in portableDefaults.keys)
        key: bind.mainGetUserDefaultOption(key: key),
      for (final key in portableLocal) key: bind.mainGetLocalOption(key: key),
    };

Future<void> _write(String key, String value) async {
  if (portableServer.contains(key)) {
    await bind.mainSetOption(key: key, value: value);
  } else if (portableLocal.contains(key)) {
    await bind.mainSetLocalOption(key: key, value: value);
  } else {
    await bind.mainSetUserDefaultOption(key: key, value: value);
  }
}

Future<void> applyPreferences(Map<String, String> values) async {
  final old = await _read();
  final changes = values.keys.where((k) => values[k] != old[k]).toList();
  if (changes.any((key) => isOptionFixed(key))) throw const FormatException();
  final written = <String>[];
  try {
    for (final k in changes) {
      written.add(k);
      await _write(k, values[k]!);
    }
    final check = await _read();
    if (changes.any((k) => check[k] != values[k]))
      throw const FormatException();
  } catch (_) {
    for (final k in written.reversed) {
      await _write(k, old[k]!);
    }
    rethrow;
  }
}

Future<void> transferSettings(BuildContext context) async {
  final ko = Platform.localeName.startsWith('ko');
  Map<String, String>? pending;
  var status = '';
  var busy = false;
  await showDialog<void>(
      context: context,
      barrierDismissible: false,
      builder: (ctx) => StatefulBuilder(builder: (ctx, refresh) {
            Future<void> run(Future<void> Function() job) async {
              if (busy) return;
              refresh(() {
                busy = true;
                status = '';
              });
              try {
                await job();
              } catch (_) {
                pending = null;
                status = ko
                    ? '설정을 확인하세요. 적용에 실패했습니다.'
                    : 'Settings could not be applied.';
              } finally {
                if (ctx.mounted)
                  refresh(() {
                    busy = false;
                  });
              }
            }

            return AlertDialog(
                title: Text(transferTitle),
                content: SingleChildScrollView(
                    child: Column(
                        mainAxisSize: MainAxisSize.min,
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                      Text(ko
                          ? 'NAS 주소와 공개키, 화면·입력 기본값만 복사합니다. 비밀번호와 기기 인증은 이전되지 않습니다. 본인이 복사한 설정만 적용하세요.'
                          : 'Includes NAS addresses, public key and display/input preferences. Pair devices separately. Only import your own settings.'),
                      if (status.isNotEmpty) Text(status),
                      if (pending != null) ...[
                        const Divider(),
                        for (final e in pending!.entries)
                          Text('${e.key} = ${e.value}'),
                      ],
                    ])),
                actions: [
                  TextButton(
                      onPressed: busy ? null : () => Navigator.pop(ctx),
                      child: Text(translate('Close'))),
                  TextButton(
                      onPressed: busy
                          ? null
                          : () => run(() async {
                                pending = null;
                                final data = exportPreferences(await _read());
                                await Clipboard.setData(
                                    ClipboardData(text: data));
                                status = ko
                                    ? '복사했습니다. 다른 기기에서 이 메뉴를 열고 붙여넣으세요.'
                                    : 'Copied. Paste from this menu on your other device.';
                              }),
                      child: Text(translate('Copy'))),
                  TextButton(
                      onPressed: busy
                          ? null
                          : () => run(() async {
                                final data = await Clipboard.getData(
                                    Clipboard.kTextPlain);
                                pending = importPreferences(data?.text ?? '');
                              }),
                      child: Text(translate('Paste'))),
                  if (pending != null)
                    FilledButton(
                        onPressed: busy
                            ? null
                            : () => run(() async {
                                  await applyPreferences(pending!);
                                  pending = null;
                                  status = ko
                                      ? '적용했습니다. 앱을 다시 열어 확인하세요.'
                                      : 'Applied. Reopen the app to refresh settings.';
                                }),
                        child: Text(ko ? '적용' : 'Apply')),
                ]);
          }));
}
