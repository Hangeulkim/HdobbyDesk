import 'dart:math';

/// Choose an advertised landscape mode. Prefer 1080 lines when aspect
/// ratios are nearly identical, not the largest possible video stream.
(int, int)? headlessResolution(
    double width, double height, Iterable<(int, int)> modes) {
  if (width <= 0 || height <= 0) return null;
  final aspect = max(width, height) / min(width, height);
  (int, int)? best;
  var bestScore = double.infinity;
  for (final (w, h) in modes) {
    if (w < 1024 || w > 2560 || h < 720 || h > 1600 || w < h) continue;
    final score = (w / h - aspect).abs() + (h - 1080).abs() / 10000;
    if (score < bestScore) {
      bestScore = score;
      best = (w, h);
    }
  }
  return best;
}
