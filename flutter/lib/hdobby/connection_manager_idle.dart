/// The connection manager polls the native client list every 500 ms.
class ConnectionManagerIdle {
  int _ticks = 0;

  // Hide the idle window once, without repeatedly invoking the window plugin.
  bool enter() => ++_ticks == 1;

  Future<bool> shouldClose({
    required bool windows,
    required Future<bool> Function() hostSynced,
    required Future<int> Function() clientCount,
  }) async {
    if (_ticks != 13) return false;
    if (windows && await hostSynced()) return false;
    return await clientCount() == 0 && _ticks >= 13;
  }

  void reset() => _ticks = 0;
}
