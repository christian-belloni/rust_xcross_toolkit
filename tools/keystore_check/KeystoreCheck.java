import java.io.File;
import java.io.InputStream;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.Key;
import java.security.KeyStore;
import java.security.MessageDigest;
import java.security.cert.CertificateFactory;
import java.util.HexFormat;
import java.util.Locale;

/**
 * Validates a Java keystore: the store password opens it, the alias exists,
 * the key password unlocks the key and, when an expected certificate is given,
 * the alias certificate matches it. Copies the keystore to the output on
 * success, so consuming actions always depend on the check.
 */
public final class KeystoreCheck {
    private static String value(String[] args, String flag) {
        for (int i = 0; i + 1 < args.length; i++) {
            if (args[i].equals(flag)) {
                return args[i + 1];
            }
        }
        throw new IllegalArgumentException("missing " + flag);
    }

    private static String optional(String[] args, String flag) {
        for (int i = 0; i + 1 < args.length; i++) {
            if (args[i].equals(flag)) {
                return args[i + 1];
            }
        }
        return "";
    }

    private static char[] password(String path) throws Exception {
        if (path.isEmpty()) {
            return new char[0];
        }
        return Files.readString(Path.of(path)).strip().toCharArray();
    }

    private static String sha256(byte[] der) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(der));
    }

    /** The DER bytes of a certificate file, PEM or DER. */
    private static byte[] certificateDer(Path path) throws Exception {
        try (InputStream in = Files.newInputStream(path)) {
            return CertificateFactory.getInstance("X.509")
                    .generateCertificate(in)
                    .getEncoded();
        }
    }

    public static void main(String[] args) throws Exception {
        Path keystorePath = Path.of(value(args, "--keystore"));
        Path output = Path.of(value(args, "--output"));
        String alias = value(args, "--alias");
        char[] storePassword = password(value(args, "--store-password-file"));
        char[] keyPassword = password(optional(args, "--key-password-file"));
        String expectedCertificate = optional(args, "--expected-certificate");
        String expectedSha256 = optional(args, "--expected-sha256")
                .toLowerCase(Locale.ROOT)
                .replace(":", "");

        KeyStore keystore = KeyStore.getInstance(new File(keystorePath.toString()), storePassword);
        if (!keystore.containsAlias(alias)) {
            throw new IllegalStateException("alias '" + alias + "' is not in " + keystorePath);
        }
        Key key = keystore.getKey(alias, keyPassword.length == 0 ? storePassword : keyPassword);
        if (key == null) {
            throw new IllegalStateException("alias '" + alias + "' has no key in " + keystorePath);
        }

        java.security.cert.Certificate certificate = keystore.getCertificate(alias);
        if (certificate == null) {
            throw new IllegalStateException("alias '" + alias + "' has no certificate in " + keystorePath);
        }
        String actual = sha256(certificate.getEncoded());
        if (!expectedCertificate.isEmpty()) {
            String wanted = sha256(certificateDer(Path.of(expectedCertificate)));
            if (!actual.equals(wanted)) {
                throw new IllegalStateException(
                        "alias '" + alias + "' certificate is " + actual
                                + ", not " + wanted + " (" + expectedCertificate + ")");
            }
        }
        if (!expectedSha256.isEmpty() && !actual.equals(expectedSha256)) {
            throw new IllegalStateException(
                    "alias '" + alias + "' certificate is " + actual + ", not " + expectedSha256);
        }

        Files.copy(keystorePath, output, StandardCopyOption.REPLACE_EXISTING);
        PrintStream out = System.out;
        out.println("Keystore OK: alias '" + alias + "' (" + key.getAlgorithm()
                + ", certificate " + actual + ")");
    }
}
