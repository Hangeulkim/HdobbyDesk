import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_hbb/common/widgets/gestures.dart';

void main() {
  test('pen lift and finger drift keep the local contact point', () {
    final down = TapDownDetails(localPosition: const Offset(40, 80));
    for (final kind in [
      PointerDeviceKind.touch,
      PointerDeviceKind.stylus,
      PointerDeviceKind.invertedStylus,
    ]) {
      final up = TapUpDetails(
        kind: kind,
        localPosition: const Offset(43, 85),
        globalPosition: const Offset(73, 112),
      );
      expect(DirectTapTracker().resolve(down, up, Duration.zero),
          down.localPosition);
    }
  });

  test('only a close, quick second tap reuses the first target', () {
    final tracker = DirectTapTracker();
    Offset tap(double x, int ms, [PointerDeviceKind kind = PointerDeviceKind.touch]) =>
        tracker.resolve(null, TapUpDetails(kind: kind, globalPosition: Offset(x, 0)),
            Duration(milliseconds: ms));
    expect(tap(50, 0).dx, 50);
    expect(tap(55, 180).dx, 50);
    expect(tap(53, 240).dx, 53);
    expect(tap(58, 600).dx, 58);
    expect(tap(66, 700).dx, 66);
    expect(tap(67, 750, PointerDeviceKind.stylus).dx, 67);
    expect(tap(70, 850, PointerDeviceKind.stylus).dx, 70);
    expect(tap(71, 870, PointerDeviceKind.stylus).dx, 71);
    tracker.reset();
    expect(tap(71, 900, PointerDeviceKind.stylus).dx, 71);
  });

  test('lifting one finger after a pinch never starts a remote drag', () {
    final gesture = CustomTouchGestureRecognizer();
    var drags = 0;
    var scales = 0;
    gesture.onOneFingerPanStart = (_) => drags++;
    gesture.onTwoFingerScaleUpdate = (_) => scales++;
    gesture.onUpdate!(ScaleUpdateDetails(pointerCount: 2));
    gesture.onEnd!(ScaleEndDetails(pointerCount: 1));
    gesture.onUpdate!(ScaleUpdateDetails(pointerCount: 1));
    expect(scales, 1);
    expect(drags, 0);
    gesture.onEnd!(ScaleEndDetails());
    gesture.onUpdate!(ScaleUpdateDetails(pointerCount: 1));
    expect(drags, 1);
    gesture.dispose();
  });

  test('rapid separate drags each begin at their local position', () {
    final gesture = CustomTouchGestureRecognizer();
    final starts = <Offset>[];
    gesture.onOneFingerPanStart = (d) => starts.add(d.localPosition);
    for (final x in [10.0, 120.0]) {
      gesture.onUpdate!(ScaleUpdateDetails(
          pointerCount: 1,
          focalPoint: Offset(x + 30, 60),
          localFocalPoint: Offset(x, 40)));
      gesture.onEnd!(ScaleEndDetails());
    }
    expect(starts, [const Offset(10, 40), const Offset(120, 40)]);
    gesture.dispose();
  });

  testWidgets('single touch tap reaches remote click beside multi-touch gestures',
      (tester) async {
    var taps = 0;
    const target = Key('remote-image');
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: RawGestureDetector(
          gestures: <Type, GestureRecognizerFactory>{
            TapGestureRecognizer:
                GestureRecognizerFactoryWithHandlers<TapGestureRecognizer>(
              () => TapGestureRecognizer(),
              (instance) => instance.onTapUp = (_) => taps++,
            ),
            HoldTapMoveGestureRecognizer: GestureRecognizerFactoryWithHandlers<
                HoldTapMoveGestureRecognizer>(
              () => HoldTapMoveGestureRecognizer(),
              (instance) => instance.onHoldDragStart = (_) {},
            ),
            DoubleFinerTapGestureRecognizer: GestureRecognizerFactoryWithHandlers<
                DoubleFinerTapGestureRecognizer>(
              () => DoubleFinerTapGestureRecognizer(),
              (instance) => instance.onDoubleFinerTap = (_) {},
            ),
            CustomTouchGestureRecognizer: GestureRecognizerFactoryWithHandlers<
                CustomTouchGestureRecognizer>(
              () => CustomTouchGestureRecognizer(),
              (instance) => instance.onOneFingerPanStart = (_) {},
            ),
          },
          child: const SizedBox.expand(
            child: ColoredBox(key: target, color: Colors.black),
          ),
        ),
      ),
    ));

    await tester.tap(find.byKey(target));
    await tester.pump(const Duration(milliseconds: 500));
    expect(taps, 1);
  });

  testWidgets('nested remote gesture regions still deliver one touch click',
      (tester) async {
    var taps = 0;
    const target = Key('nested-remote-image');
    Map<Type, GestureRecognizerFactory> gestures() => {
          TapGestureRecognizer:
              GestureRecognizerFactoryWithHandlers<TapGestureRecognizer>(
            () => TapGestureRecognizer(),
            (instance) => instance.onTapUp = (_) => taps++,
          ),
          HoldTapMoveGestureRecognizer: GestureRecognizerFactoryWithHandlers<
              HoldTapMoveGestureRecognizer>(
            () => HoldTapMoveGestureRecognizer(),
            (instance) => instance.onHoldDragStart = (_) {},
          ),
          DoubleFinerTapGestureRecognizer: GestureRecognizerFactoryWithHandlers<
              DoubleFinerTapGestureRecognizer>(
            () => DoubleFinerTapGestureRecognizer(),
            (instance) => instance.onDoubleFinerTap = (_) {},
          ),
          CustomTouchGestureRecognizer: GestureRecognizerFactoryWithHandlers<
              CustomTouchGestureRecognizer>(
            () => CustomTouchGestureRecognizer(),
            (instance) => instance.onOneFingerPanStart = (_) {},
          ),
        };
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: RawGestureDetector(
          gestures: gestures(),
          child: RawGestureDetector(
            gestures: gestures(),
            child: const SizedBox.expand(
              child: ColoredBox(key: target, color: Colors.black),
            ),
          ),
        ),
      ),
    ));

    await tester.tap(find.byKey(target));
    await tester.pump(const Duration(milliseconds: 500));
    expect(taps, 1);
  });

  testWidgets('duplicate simultaneous touch pointers deliver one click',
      (tester) async {
    var taps = 0;
    const target = Key('duplicate-touch-image');
    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: RawGestureDetector(
          gestures: <Type, GestureRecognizerFactory>{
            TapGestureRecognizer:
                GestureRecognizerFactoryWithHandlers<TapGestureRecognizer>(
              () => TapGestureRecognizer(),
              (instance) => instance.onTapUp = (_) => taps++,
            ),
            HoldTapMoveGestureRecognizer: GestureRecognizerFactoryWithHandlers<
                HoldTapMoveGestureRecognizer>(
              () => HoldTapMoveGestureRecognizer(),
              (instance) => instance.onHoldDragStart = (_) {},
            ),
            DoubleFinerTapGestureRecognizer: GestureRecognizerFactoryWithHandlers<
                DoubleFinerTapGestureRecognizer>(
              () => DoubleFinerTapGestureRecognizer(),
              (instance) => instance.onDoubleFinerTap = (_) {},
            ),
            CustomTouchGestureRecognizer: GestureRecognizerFactoryWithHandlers<
                CustomTouchGestureRecognizer>(
              () => CustomTouchGestureRecognizer(),
              (instance) => instance.onOneFingerPanStart = (_) {},
            ),
          },
          child: const SizedBox.expand(
            child: ColoredBox(key: target, color: Colors.black),
          ),
        ),
      ),
    ));

    final point = tester.getCenter(find.byKey(target));
    final first = await tester.startGesture(point, pointer: 4);
    final duplicate = await tester.startGesture(point, pointer: 104);
    await first.up();
    await duplicate.up();
    await tester.pump(const Duration(milliseconds: 500));
    expect(taps, 1);
  });
}
