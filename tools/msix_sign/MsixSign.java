import java.io.File;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.KeyStore;
import java.util.Enumeration;

import net.jsign.AuthenticodeSigner;
import net.jsign.DigestAlgorithm;
import net.jsign.KeyStoreBuilder;
import net.jsign.appx.APPXFile;

/** Signs an MSIX package with jsign-core. */
public final class MsixSign {
    public static void main(String[] args) throws Exception {
        File input = null;
        File output = null;
        File certificate = null;
        File passwordPath = null;
        String passwordEnv = "MSIX_CERT_PASSWORD";
        String timestampUrl = "";

        for (int i = 0; i < args.length; i++) {
            switch (args[i]) {
                case "--input":
                    input = new File(args[++i]);
                    break;
                case "--output":
                    output = new File(args[++i]);
                    break;
                case "--certificate":
                    certificate = new File(args[++i]);
                    break;
                case "--password-env":
                    passwordEnv = args[++i];
                    break;
                case "--password-path":
                    passwordPath = new File(args[++i]);
                    break;
                case "--timestamp-url":
                    timestampUrl = args[++i];
                    break;
                default:
                    throw new IllegalArgumentException("unknown argument: " + args[i]);
            }
        }
        if (input == null || output == null || certificate == null) {
            throw new IllegalArgumentException("--input, --output and --certificate are required");
        }

        String password = "";
        if (passwordPath != null) {
            password = Files.readString(passwordPath.toPath()).strip();
        } else if (!passwordEnv.isEmpty()) {
            password = System.getenv(passwordEnv);
            if (password == null) {
                throw new IllegalStateException("environment variable " + passwordEnv + " is not set");
            }
        }

        // jsign signs in place, so sign a copy at the declared output path.
        // The source is a read-only Bazel artifact, so make the copy writable.
        Files.copy(input.toPath(), output.toPath(), StandardCopyOption.REPLACE_EXISTING);
        if (!output.setWritable(true)) {
            throw new IllegalStateException("cannot make " + output + " writable");
        }

        KeyStore keystore = new KeyStoreBuilder()
                .keystore(certificate)
                .storepass(password)
                .storetype("PKCS12")
                .build();

        String alias = null;
        Enumeration<String> aliases = keystore.aliases();
        while (aliases.hasMoreElements()) {
            String candidate = aliases.nextElement();
            if (keystore.isKeyEntry(candidate)) {
                alias = candidate;
                break;
            }
        }
        if (alias == null) {
            throw new IllegalStateException("no private key found in " + certificate);
        }

        AuthenticodeSigner signer = new AuthenticodeSigner(keystore, alias, password)
                .withDigestAlgorithm(DigestAlgorithm.SHA256);
        if (!timestampUrl.isEmpty()) {
            signer = signer.withTimestamping(true).withTimestampingAuthority(timestampUrl);
        }

        try (APPXFile file = new APPXFile(output)) {
            signer.sign(file);
        }
    }

    private MsixSign() {}
}
