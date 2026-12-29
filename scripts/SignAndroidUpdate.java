import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.Signature;
import java.security.interfaces.RSAPublicKey;
import java.util.Base64;
import java.util.HexFormat;
import java.util.Locale;

// Local release packaging only. No key material is written into the repository.
class SignAndroidUpdate {
    private static String digest(byte[] input) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(input));
    }

    public static void main(String[] args) throws Exception {
        var store = KeyStore.getInstance(Path.of(args[0]).toFile(),
                System.getenv("HD_STORE_PASS").toCharArray());
        var cert = store.getCertificate(args[1]);
        var key = (RSAPublicKey) cert.getPublicKey();
        var apk = Path.of(args[2]);
        int build = Integer.parseInt(args[3]);
        if (build < 1 || !apk.getFileName().toString().equals("HdobbyDesk-Android-arm64-" + build + ".apk")
                || !digest(cert.getEncoded()).equalsIgnoreCase(System.getenv("HD_CERT"))
                || key.getModulus().bitLength() != 3072 || key.getPublicExponent().intValueExact() != 65537) {
            throw new IllegalArgumentException("Check the APK signer and build");
        }
        var modulus = key.getModulus().toString(16).toUpperCase(Locale.ROOT);
        String header = "hdobby-v1 android " + build + " " + digest(Files.readAllBytes(apk)) + "\n";
        var signer = Signature.getInstance("SHA256withRSA");
        signer.initSign((PrivateKey) store.getKey(args[1], System.getenv("HD_KEY_PASS").toCharArray()));
        signer.update(header.getBytes(StandardCharsets.US_ASCII));
        var signature = signer.sign();
        signer.initVerify(key);
        signer.update(header.getBytes(StandardCharsets.US_ASCII));
        if (!signer.verify(signature)) throw new IllegalStateException("Signature verification failed");
        Files.writeString(apk.resolveSibling("android.update"),
                header + modulus + "\n" + Base64.getEncoder().encodeToString(signature) + "\n",
                StandardCharsets.US_ASCII);
        System.out.println(digest(modulus.getBytes(StandardCharsets.US_ASCII)));
    }
}
