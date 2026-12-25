import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_hbb/hdobby/secrets.dart';
import 'package:flutter_hbb/hdobby/portable_settings.dart';
import 'package:flutter_hbb/models/model.dart';
import 'package:flutter_hbb/desktop/pages/desktop_home_page.dart';

class _Canvas extends Fake implements CanvasModel {
  @override
  void resetOffset() {}
}

class _Peer extends Fake implements FFI {
  @override
  final CanvasModel canvasModel = _Canvas();
  // Any access to inputModel throws. Connecting must not send pointer input.
}

void main() {
  test('display setup and restoration only affect local cursor state', () {
    final peer = _Peer();
    final cursor = CursorModel(WeakReference<FFI>(peer));
    cursor.updateDisplayOrigin(0, 0);
    cursor.updateDisplayOrigin(-1920, 0);
    cursor.updateDisplayOriginWithCursor(-1920, 0, -1800, 200);
    expect(cursor.x, 120);
    expect(cursor.y, 200);
    cursor.dispose();
  });

  test('secure generator format and independent samples', () {
    final passwords = List.generate(64, (_) => randomPassword());
    expect(passwords.toSet().length, 64);
    for (final value in passwords) {
      expect(value.length, 32);
      for (final pattern in ['[0-9]', '[a-z]', '[A-Z]']) {
        expect(value.contains(RegExp(pattern)), isTrue);
      }
    }
    expect(randomRecoveryCode(), matches(RegExp(r'^[a-f0-9]{64}$')));
  });

  test('allowlisted settings roundtrip and reject credentials', () {
    final options = {
      'custom-rendezvous-server': 'relay.example.invalid:21116',
      'key': base64Encode(List.filled(32, 1)),
      'relay-server': 'relay.example.invalid:21117',
      'image_quality': 'balanced',
      'touch-mode': 'Y'
    };
    final confidential = randomPassword();
    final encoded = exportPreferences({
      ...options,
      'password': confidential,
      'pq-controller-test': 'Y',
      'unlock-pin': confidential,
      'token': confidential,
      'verified-pq-test': confidential,
      'recovery': confidential
    });
    expect(importPreferences(encoded), options);
    expect(encoded, isNot(contains(confidential)));
    for (final bad in [
      'password',
      'verified-pq-test',
      'approve-mode',
      'enable-check-update'
    ]) {
      expect(() => importPreferences(encoded.replaceFirst('touch-mode', bad)),
          throwsFormatException);
    }
    expect(() => importPreferences(encoded.replaceFirst('balanced', 'bogus')),
        throwsFormatException);
    expect(
        () => importPreferences(
            encoded.replaceFirst('relay.example.invalid', 'evil/path')),
        throwsFormatException);
    expect(
        importPreferences(
            exportPreferences({'key': options['key']!, 'touch-mode': 'N'})),
        {'touch-mode': 'N'});
  });

  testWidgets(
      'recovery requires explicit acknowledgement and allows cancellation',
      (tester) async {
    bool? result;
    await tester.pumpWidget(MaterialApp(
        home: Builder(
            builder: (ctx) => Scaffold(
                body: TextButton(
                    onPressed: () async {
                      result =
                          await confirmRecoveryCode(ctx, 'demo-code', false);
                    },
                    child: const Text('Open'))))));
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    expect(find.text('demo-code'), findsNothing);
    expect(tester.widget<FilledButton>(find.byType(FilledButton)).onPressed,
        isNull);
    await tester.tap(find.text('Show code'));
    await tester.pumpAndSettle();
    expect(find.text('demo-code'), findsOneWidget);
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(result, isFalse);
    await tester.tap(find.text('Open'));
    await tester.pumpAndSettle();
    await tester.tap(find.byType(Checkbox));
    await tester.pumpAndSettle();
    await tester.tap(find.byType(FilledButton));
    await tester.pumpAndSettle();
    expect(result, isTrue);
  });
}
