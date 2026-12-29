import 'dart:math' as math;
import 'dart:ui';

/// The Scaffold already removed the IME. Only reserve the shortcut strip here.
const shortcutHeight = 44.0;

Size typingViewport(Size available) =>
    Size(available.width, math.max(0.0, available.height - shortcutHeight));

({double scale, Offset offset})? fitWhileTyping(
    Size display, Size viewport, double previousScale) {
  if (display.isEmpty ||
      viewport.isEmpty ||
      previousScale <= 0 ||
      !display.isFinite ||
      !viewport.isFinite ||
      !previousScale.isFinite) {
    return null;
  }
  final scale = math.min(
      previousScale,
      math.min(
          viewport.width / display.width, viewport.height / display.height));
  return (
    scale: scale,
    offset: Offset((viewport.width - display.width * scale) / 2,
        (viewport.height - display.height * scale) / 2)
  );
}
