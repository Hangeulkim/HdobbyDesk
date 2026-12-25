package com.hdobby.hdobbydesk;

import android.os.Build;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyInfo;
import android.security.keystore.KeyProperties;
import java.math.BigInteger;
import java.security.*;
import java.security.interfaces.ECPublicKey;
import java.security.spec.ECGenParameterSpec;
import java.security.spec.ECPoint;

public final class DeviceProof {
    private static final String ALIAS = "HdobbyDesk.PeerProof.v3";
    private static final String PROVIDER = "AndroidKeyStore";
    public native void bindNative();

    private static void coordinate(BigInteger value, byte[] output, int start) {
        if (value.signum() < 0 || value.bitLength() > 256) throw new IllegalArgumentException();
        byte[] bytes = value.toByteArray();
        int size = Math.min(32, bytes.length);
        System.arraycopy(bytes, bytes.length - size, output, start + 32 - size, size);
    }

    @SuppressWarnings("deprecation")
    public synchronized byte[] perform(byte[] challenge) throws Exception {
        if (Build.VERSION.SDK_INT < 23 || (challenge.length != 0 && challenge.length != 32))
            throw new GeneralSecurityException("Unsupported platform or challenge");
        KeyStore store = KeyStore.getInstance(PROVIDER);
        store.load(null);
        if (!store.containsAlias(ALIAS)) {
            KeyPairGenerator generator = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, PROVIDER);
            generator.initialize(new KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_SIGN)
                .setAlgorithmParameterSpec(new ECGenParameterSpec("secp256r1"))
                .setDigests(KeyProperties.DIGEST_SHA256).build());
            generator.generateKeyPair();
        }
        PrivateKey key = (PrivateKey) store.getKey(ALIAS, null);
        KeyInfo info = KeyFactory.getInstance(key.getAlgorithm(), PROVIDER).getKeySpec(key, KeyInfo.class);
        boolean hardware = Build.VERSION.SDK_INT >= 31
            ? (info.getSecurityLevel() == KeyProperties.SECURITY_LEVEL_TRUSTED_ENVIRONMENT ||
               info.getSecurityLevel() == KeyProperties.SECURITY_LEVEL_STRONGBOX)
            : info.isInsideSecureHardware();
        if (!hardware || info.getOrigin() != KeyProperties.ORIGIN_GENERATED)
            throw new GeneralSecurityException("Hardware-backed signing key required");
        if (challenge.length == 0) {
            ECPoint point = ((ECPublicKey) store.getCertificate(ALIAS).getPublicKey()).getW();
            byte[] result = new byte[65];
            result[0] = 4;
            coordinate(point.getAffineX(), result, 1);
            coordinate(point.getAffineY(), result, 33);
            return result;
        }
        Signature signature = Signature.getInstance("SHA256withECDSA");
        signature.initSign(key);
        signature.update(challenge);
        return signature.sign();
    }
}
