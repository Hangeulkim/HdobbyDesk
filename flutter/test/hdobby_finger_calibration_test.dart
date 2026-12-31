import 'package:flutter/material.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter_hbb/common/widgets/gestures.dart';
import 'package:flutter_hbb/hdobby/finger_calibration.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('an accepted finger tap uses first contact even with diagonal drift',
      () {
    final down = TapDownDetails(localPosition: const Offset(100, 150));
    final up = TapUpDetails(
        kind: PointerDeviceKind.touch,
        globalPosition: const Offset(160, 207),
        localPosition: const Offset(110, 160));
    expect(DirectTapTracker().resolve(down, up, Duration.zero),
        down.localPosition);
  });

  test('rejects excessive, inconsistent or malformed corrections', () {
    expect(fingerCorrection(List.filled(5, const Offset(14, 0))), isNull);
    expect(
        fingerCorrection([
          Offset.zero,
          Offset.zero,
          Offset.zero,
          const Offset(20, 10),
          const Offset(-20, 0)
        ]),
        isNull);
    for (final value in ['NaN,1', '99,2', '1', '2,x', 'Infinity,0']) {
      expect(readFingerCorrection(value), Offset.zero);
    }
    expect(readFingerCorrection('-4.0,-5.0'), const Offset(-4, -5));
  });

  testWidgets(
      'tap five targets and confirm a lower-right bias with one outlier',
      (tester) async {
    Offset? result;
    await tester.pumpWidget(MaterialApp(
        home: Builder(
            builder: (context) => TextButton(
                onPressed: () async {
                  result = await showDialog<Offset>(
                      context: context,
                      builder: (_) => const FingerCalibration());
                },
                child: const Text('start')))));
    await tester.tap(find.text('start'));
    await tester.pumpAndSettle();
    for (var i = 0; i < 5; i++) {
      final target = tester.getCenter(find.byIcon(Icons.gps_fixed));
      if (i == 0) {
        await tester.tapAt(target, kind: PointerDeviceKind.stylus);
        await tester.pump();
        expect(find.text('1 / 5'), findsOneWidget);
      }
      await tester
          .tapAt(target + (i == 2 ? const Offset(-18, 7) : const Offset(4, 5)));
      await tester.pump();
    }
    expect(result, isNull);
    await tester.tap(find.text('Apply correction'));
    await tester.pumpAndSettle();
    expect(result, const Offset(-4, -5));
  });
}
