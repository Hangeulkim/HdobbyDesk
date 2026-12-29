import 'package:flutter/material.dart';
import 'package:flutter_hbb/hdobby/android_typing_bar.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  for (final width in [320.0, 820.0]) {
    testWidgets('fixed menu and dismiss buttons at width $width',
        (tester) async {
      tester.view.physicalSize = Size(width, 360);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);
      var menu = 0;
      var hide = 0;
      var remote = 0;
      Widget page(String panel) => MaterialApp(
            home: MediaQuery(
              data: MediaQueryData(
                  size: Size(width, 360),
                  padding: const EdgeInsets.only(right: 48)),
              child: SafeArea(
                child: Stack(fit: StackFit.expand, children: [
                  Listener(
                      behavior: HitTestBehavior.opaque,
                      onPointerDown: (_) => remote++),
                  Align(
                    alignment: Alignment.bottomCenter,
                    child: AndroidTypingBar(
                      onHide: () => hide++,
                      onMenu: () => menu++,
                      panel: panel,
                      children: List.generate(24,
                          (i) => SizedBox(width: 50, child: Text('key $i'))),
                    ),
                  ),
                ]),
              ),
            ),
          );
      await tester.pumpWidget(page('main'));
      final close = find.widgetWithIcon(IconButton, Icons.keyboard_hide);
      final rect = tester.getRect(close);
      expect(rect.right, lessThanOrEqualTo(width - 48));
      expect(rect.height, greaterThanOrEqualTo(40));
      await tester.drag(
          find.byType(SingleChildScrollView), const Offset(-240, 0));
      await tester.pumpAndSettle();
      expect(tester.getRect(close), rect);
      await tester.tap(find.byIcon(Icons.menu));
      await tester.tap(close);
      expect([menu, hide, remote], [1, 1, 0]);
      await tester.pumpWidget(page('fn'));
      expect(tester.getTopLeft(find.text('key 0')).dx, 0);
      await tester.tapAt(const Offset(50, 50));
      expect(remote, 1);
    });
  }
  test('bright controls on an opaque navigation background', () {
    expect(remoteNavStyle.systemNavigationBarIconBrightness, Brightness.light);
    expect(remoteNavColor.alpha, 255);
    expect(remoteNavColor.computeLuminance(), lessThan(0.1));
  });
}
