import 'dart:convert';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';
import 'package:pointycastle/export.dart';

const releasePin =
    'f36f9b186e98fee9d7841a5cf132a39bfe6ac920f5be227a650c91fa23a0354c';

// SHA-256 of the Android release signer's RSA modulus, never a private key.
const androidReleasePin =
    'cc5a25bd700c088641cff776d4c10747045bc661bf013d3e1b9512d608b80bf1';

enum UpdateMode { off, notify, install }

UpdateMode updateMode(bool check, bool install) => !check
    ? UpdateMode.off
    : install
        ? UpdateMode.install
        : UpdateMode.notify;

class VerifiedRelease {
  final int build;
  final String digest;
  const VerifiedRelease._(this.build, this.digest);

  static VerifiedRelease? parse(String raw, String channel, int current) {
    if (raw.length > 2048 || current < 1) return null;
    final lines = raw.split('\n');
    if (lines.length != 4 || lines.last.isNotEmpty) return null;
    final fields = lines.first.split(' ');
    final androidSigner = channel == 'android' && lines[1].length == 768;
    final pin = androidSigner ? androidReleasePin : releasePin;
    if (fields.length != 4 ||
        fields[0] != 'hdobby-v1' ||
        fields[1] != channel ||
        !RegExp(r'^[1-9][0-9]{0,9}$').hasMatch(fields[2]) ||
        !RegExp(r'^[0-9a-f]{64}$').hasMatch(fields[3]) ||
        lines[1].length != (androidSigner ? 768 : 1024) ||
        !RegExp(r'^[0-9A-F]+$').hasMatch(lines[1]) ||
        sha256.convert(ascii.encode(lines[1])).toString() != pin) {
      return null;
    }
    final build = int.parse(fields[2]);
    if (build <= current || build > 2147483647) return null;
    try {
      final key =
          RSAPublicKey(BigInt.parse(lines[1], radix: 16), BigInt.from(65537));
      final verifier = Signer('SHA-256/RSA')
        ..init(false, PublicKeyParameter<RSAPublicKey>(key));
      final message = Uint8List.fromList(ascii.encode(lines.first + '\n'));
      final signature = base64Decode(lines[2]);
      if (signature.length != (androidSigner ? 384 : 512) ||
          !verifier.verifySignature(message, RSASignature(signature))) {
        return null;
      }
      return VerifiedRelease._(build, fields[3]);
    } on Exception {
      return null;
    }
  }
}
