import 'dart:math';

String randomPassword() {
  final random = Random.secure();
  const chars =
      'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_';
  for (var attempt = 0; attempt < 64; attempt++) {
    final value =
        List.generate(32, (_) => chars[random.nextInt(chars.length)]).join();
    if (value.contains(RegExp('[A-Z]')) &&
        value.contains(RegExp('[a-z]')) &&
        value.contains(RegExp('[0-9]'))) return value;
  }
  throw StateError('Secure password generation failed');
}

String randomRecoveryCode() {
  final random = Random.secure();
  return List.generate(
      32, (_) => random.nextInt(256).toRadixString(16).padLeft(2, '0')).join();
}
