import 'dart:ui';
import 'package:flutter_hbb/hdobby/keyboard_viewport.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  TypingAnchor anchor(Offset? point) => TypingAnchor(
        origin: const Offset(-120, -80),
        scale: 0.5,
        pointer: point,
        canvas: const Size(840, 400),
        screen: const Size(2100, 1000),
        display: const Size(1920, 1080),
      );

  for (final (room, expectedY) in const [
    (Size(384, 410), 342.0),
    (Size(840, 146), 78.0),
    (Size(320, 138), 70.5)
  ]) {
    test('lift a covered line without scaling or shifting X in $room', () {
      final viewport = typingViewport(room);
      expect(viewport.height, room.height - 44);
      const tap = Offset(600, 940);
      final snapshot = anchor(tap);
      final offset = snapshot.offsetFor(viewport);
      expect(offset.dx, snapshot.origin.dx);
      final painted = offset + tap * snapshot.scale;
      expect(painted.dy, expectedY);
      expect((painted - offset) / snapshot.scale, tap);
    });
  }

  test('do not move visible lines, unknown pointers or offscreen echoes', () {
    for (final point in [
      null,
      const Offset(-10000, -10000),
      const Offset(100, 850),
      const Offset(700, 1050),
      const Offset(600, 260)
    ]) {
      final snapshot = anchor(point);
      expect(snapshot.offsetFor(const Size(840, 120)), snapshot.origin);
    }
  });

  test('IME animation and suggestion rows never accumulate offsets', () {
    final snapshot = anchor(const Offset(600, 840));
    for (final height in [200.0, 120.0, 170.0, 120.0, 400.0]) {
      final offset = snapshot.offsetFor(Size(840, height));
      expect(offset.dy, height == 400 ? -80 : height - 444);
    }
    expect(snapshot.offsetFor(typingViewport(const Size(840, 40))),
        snapshot.origin);
  });

  test('keep the bottom line readable on a centered portrait desktop', () {
    const portrait = TypingAnchor(
      origin: Offset(0, 292),
      scale: 0.2,
      pointer: Offset(960, 1075),
      canvas: Size(384, 800),
      screen: Size(1152, 2400),
      display: Size(1920, 1080),
    );
    expect(portrait.offsetFor(const Size(384, 300)), const Offset(0, 61));
  });
}
