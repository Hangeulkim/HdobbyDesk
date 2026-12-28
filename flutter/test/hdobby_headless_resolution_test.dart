import 'package:flutter_hbb/hdobby/headless_resolution.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  const modes = [(2560, 1440), (2304, 1080), (1920, 1080), (1600, 1200)];

  test('wide phone selects the same screen before and after rotation', () {
    expect(headlessResolution(2316, 1080, modes), (2304, 1080));
    expect(headlessResolution(1080, 2316, modes), (2304, 1080));
  });

  test('prefers full HD among matching ratios and fits tablets', () {
    expect(headlessResolution(1280, 720, modes), (1920, 1080));
    expect(headlessResolution(2048, 1536, modes), (1600, 1200));
  });

  test('never invents a mode or requests an oversized stream', () {
    expect(headlessResolution(2304, 1080, [(1920, 1080)]), (1920, 1080));
    expect(headlessResolution(2304, 1080, [(3840, 2160)]), isNull);
    expect(headlessResolution(0, 0, modes), isNull);
  });
}
