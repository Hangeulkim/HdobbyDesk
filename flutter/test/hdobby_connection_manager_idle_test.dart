import 'dart:async';
import 'package:flutter_hbb/hdobby/connection_manager_idle.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  for (final windows in [true, false]) {
    for (final synced in [true, false]) {
      test('idle manager on Windows=$windows with host=$synced', () async {
        final idle = ConnectionManagerIdle();
        for (var session = 0; session < 2; session++) {
          for (var i = 0; i < 30; i++) {
            expect(idle.enter(), i == 0);
            final close = await idle.shouldClose(
              windows: windows,
              hostSynced: () async => synced,
              clientCount: () async => 0,
            );
            expect(close, i == 12 && !(windows && synced));
          }
          idle.reset();
        }
      });
    }
  }

  test('an incoming client during the idle check prevents close', () async {
    final idle = ConnectionManagerIdle();
    for (var i = 0; i < 13; i++) {
      idle.enter();
    }
    final count = Completer<int>();
    final close = idle.shouldClose(
      windows: true,
      hostSynced: () async => false,
      clientCount: () => count.future,
    );
    idle.reset();
    count.complete(0);
    expect(await close, isFalse);
  });

  test('a native client arriving before its tab prevents close', () async {
    final idle = ConnectionManagerIdle();
    for (var i = 0; i < 13; i++) {
      idle.enter();
    }
    expect(
        await idle.shouldClose(
          windows: true,
          hostSynced: () async => false,
          clientCount: () async => 1,
        ),
        isFalse);
  });
}
