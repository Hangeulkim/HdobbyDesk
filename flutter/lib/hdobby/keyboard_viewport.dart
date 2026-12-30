import 'dart:math' as math;
import 'dart:ui';

/// The Scaffold already removed the IME. Only reserve the shortcut strip here.
const shortcutHeight = 44.0;

Size typingViewport(Size available) =>
    Size(available.width, math.max(0.0, available.height - shortcutHeight));

/// Snapshot once per keyboard opening. Recompute from the original transform
/// for each IME inset change, never from the previous animation frame.
class TypingAnchor {
  final Offset origin;
  final double scale;
  final Offset? pointer;
  final Size canvas;
  final Size screen;
  final Size display;

  const TypingAnchor({
    required this.origin,
    required this.scale,
    required this.pointer,
    required this.canvas,
    required this.screen,
    required this.display,
  });

  Offset offsetFor(Size viewport) {
    final point = pointer;
    if (point == null ||
        !point.isFinite ||
        !viewport.isFinite ||
        viewport.isEmpty ||
        !scale.isFinite ||
        scale <= 0 ||
        !(Offset.zero & display).contains(point)) {
      return origin;
    }
    final tap = origin + point * scale;
    if (!(Offset.zero & canvas).contains(tap)) return origin;
    // Leave room for the lower half of the input line, even near the taskbar.
    final clearance = math.min(24.0, viewport.height / 4);
    final lift = math.max(0.0, tap.dy + clearance - viewport.height);
    return origin.translate(0, -lift);
  }
}
