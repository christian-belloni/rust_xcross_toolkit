import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.cert.CertPath;
import java.security.cert.Certificate;
import java.security.cert.CertificateFactory;
import java.util.ArrayList;
import java.util.Enumeration;
import java.util.List;
import java.util.zip.ZipFile;

import jdk.security.jarsigner.JarSigner;

/** Jar-signs an Android App Bundle (AAB) with the JDK JarSigner API. */
public final class AabSign {
    public static void main(String[] args) throws Exception {
        File input = null;
        File output = null;
        File keystoreFile = null;
        File storePasswordFile = null;
        File storePasswordPath = null;
        File keyPasswordFile = null;
        File keyPasswordPath = null;
        String alias = null;
        String storePasswordEnv = "ANDROID_KEYSTORE_PASSWORD";
        String keyPasswordEnv = "";

        for (int i = 0; i < args.length; i++) {
            switch (args[i]) {
                case "--input":
                    input = new File(args[++i]);
                    break;
                case "--output":
                    output = new File(args[++i]);
                    break;
                case "--keystore":
                    keystoreFile = new File(args[++i]);
                    break;
                case "--alias":
                    alias = args[++i];
                    break;
                case "--storepass-env":
                    storePasswordEnv = args[++i];
                    break;
                case "--storepass-file":
                    storePasswordFile = new File(args[++i]);
                    break;
                case "--storepass-path":
                    storePasswordPath = new File(args[++i]);
                    break;
                case "--keypass-env":
                    keyPasswordEnv = args[++i];
                    break;
                case "--keypass-file":
                    keyPasswordFile = new File(args[++i]);
                    break;
                case "--keypass-path":
                    keyPasswordPath = new File(args[++i]);
                    break;
                default:
                    throw new IllegalArgumentException("unknown argument: " + args[i]);
            }
        }
        if (input == null || output == null || keystoreFile == null) {
            throw new IllegalArgumentException("--input, --output and --keystore are required");
        }

        String storePassword;
        if (storePasswordPath != null) {
            storePassword = readPassword(storePasswordPath);
        } else if (storePasswordFile != null) {
            storePassword = readPassword(storePasswordFile);
        } else {
            storePassword = System.getenv(storePasswordEnv);
        }
        if (storePassword == null) {
            throw new IllegalStateException("environment variable " + storePasswordEnv + " is not set");
        }
        String keyPassword = storePassword;
        if (keyPasswordPath != null) {
            keyPassword = readPassword(keyPasswordPath);
        } else if (keyPasswordFile != null) {
            keyPassword = readPassword(keyPasswordFile);
        } else if (!keyPasswordEnv.isEmpty()) {
            keyPassword = System.getenv(keyPasswordEnv);
            if (keyPassword == null) {
                throw new IllegalStateException("environment variable " + keyPasswordEnv + " is not set");
            }
        }

        KeyStore keystore = KeyStore.getInstance(keystoreFile, storePassword.toCharArray());

        if (alias == null) {
            Enumeration<String> aliases = keystore.aliases();
            while (aliases.hasMoreElements()) {
                String candidate = aliases.nextElement();
                if (keystore.isKeyEntry(candidate)) {
                    alias = candidate;
                    break;
                }
            }
        }
        if (alias == null) {
            throw new IllegalStateException("no private key found in " + keystoreFile);
        }

        PrivateKey key = (PrivateKey) keystore.getKey(alias, keyPassword.toCharArray());
        List<Certificate> certificates = new ArrayList<>();
        for (Certificate certificate : keystore.getCertificateChain(alias)) {
            certificates.add(certificate);
        }
        CertPath certPath = CertificateFactory.getInstance("X.509").generateCertPath(certificates);

        JarSigner signer = new JarSigner.Builder(key, certPath)
                .digestAlgorithm("SHA-256")
                // The JDK derives the .SF/.RSA entry names from this, and
                // rejects names longer than 8 characters.
                .signerName(signerName(alias))
                .build();

        try (ZipFile zip = new ZipFile(input); OutputStream out = new FileOutputStream(output)) {
            signer.sign(zip, out);
        }
    }

    /** Derives the 8-character signature block base name from an alias. */
    static String signerName(String alias) {
        StringBuilder name = new StringBuilder();
        for (int i = 0; i < alias.length() && name.length() < 8; i++) {
            char c = alias.charAt(i);
            if (Character.isLetterOrDigit(c)) {
                name.append(Character.toUpperCase(c));
            }
        }
        return name.length() == 0 ? "SIGNER" : name.toString();
    }

    private static String readPassword(File file) throws IOException {
        return Files.readString(file.toPath()).strip();
    }

    private AabSign() {}
}
