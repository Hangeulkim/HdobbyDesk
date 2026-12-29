import 'dart:ui';
import 'package:flutter_hbb/hdobby/keyboard_viewport.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  const display = Size(1920, 1080);
  for (final room in const [Size(384, 410), Size(840, 146), Size(320, 138)]) {
    test('keeps bottom and right edges visible in $room', () {
      final viewport = typingViewport(room);
      final fit = fitWhileTyping(display, viewport, 1)!;
      expect(viewport.height, room.height - 44);
      expect(fit.offset.dx, greaterThanOrEqualTo(-1e-8));
      expect(fit.offset.dy, greaterThanOrEqualTo(-1e-8));
      expect(fit.offset.dy + display.height * fit.scale,
          lessThanOrEqualTo(viewport.height + 1e-8));
      expect(fit.offset.dx + display.width * fit.scale,
          lessThanOrEqualTo(viewport.width + 1e-8));
      const tap = Offset(1830, 1050);
      final painted = fit.offset + tap * fit.scale;
      expect(
          ((painted - fit.offset) / fit.scale - tap).distance, lessThan(1e-8));
    });
  }
  test('never zooms in and ignores transient zero-size layouts', () {
    expect(fitWhileTyping(display, const Size(500, 300), 0.1)!.scale, 0.1);
    expect(fitWhileTyping(display, typingViewport(const Size(500, 42)), 1),
        isNull);
    expect(fitWhileTyping(Size.zero, display, 1), isNull);
  });
}
