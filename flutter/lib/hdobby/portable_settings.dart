import 'dart:convert';

const portableServer = {'custom-rendezvous-server', 'relay-server', 'key'};
const portableLocal = {
  'touch-mode',
  'reverse_mouse_wheel',
  'swap-left-right-mouse'
};
const flags = {'', 'Y', 'N'};
const portableDefaults = {
  'view_style': {'', 'original', 'adaptive'},
  'scroll_style': {'', 'scrollauto', 'scrollbar', 'scrolledge'},
  'image_quality': {'', 'best', 'balanced', 'low'},
  'show_remote_cursor': flags,
  'show_quality_monitor': flags,
  'follow_remote_cursor': flags,
  'zoom-cursor': flags,
};

bool validPreference(String name, String value) {
  if (portableLocal.contains(name)) return flags.contains(value);
  if (portableDefaults.containsKey(name))
    return portableDefaults[name]!.contains(value);
  if (!portableServer.contains(name)) return false;
  if (name == 'key') {
    return RegExp(r'^[A-Za-z0-9+/]{43}=$').hasMatch(value) &&
        base64Decode(value).length == 32;
  }
  if (name == 'relay-server' && value.isEmpty) return true;
  final match =
      RegExp(r'^([a-zA-Z0-9.-]{1,253}|\[[a-fA-F0-9:]+\])(?::([0-9]{1,5}))?$')
          .firstMatch(value);
  if (match == null) return false;
  final port = int.parse(match[2] ?? '1');
  return port > 0 && port <= 65535;
}

String exportPreferences(Map<String, String> input) {
  final values = <String, String>{};
  for (final e in input.entries) {
    if (validPreference(e.key, e.value)) values[e.key] = e.value;
  }
  if (!values.keys.toSet().containsAll(portableServer)) {
    values.removeWhere((key, _) => portableServer.contains(key));
  }
  return jsonEncode({'format': 'HdobbyDesk-settings-1', 'values': values});
}

Map<String, String> importPreferences(String text) {
  if (text.length > 4096) throw const FormatException();
  final obj = jsonDecode(text);
  if (obj is! Map ||
      obj.length != 2 ||
      obj['format'] != 'HdobbyDesk-settings-1' ||
      obj['values'] is! Map) throw const FormatException();
  final values = Map<String, String>.from(obj['values']);
  final keys = values.keys.toSet();
  if (keys.isEmpty ||
      (keys.any(portableServer.contains) &&
          !keys.containsAll(portableServer)) ||
      values.entries.any((e) => !validPreference(e.key, e.value))) {
    throw const FormatException();
  }
  return values;
}
