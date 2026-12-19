import java.io.File;
import java.io.PrintStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.Key;
import java.security.KeyStore;

/**
 * Validates a Java keystore: the store password opens it, the alias exists and
 * the key password unlocks the key. Copies the keystore to the output on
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

    public static void main(String[] args) throws Exception {
        Path keystorePath = Path.of(value(args, "--keystore"));
        Path output = Path.of(value(args, "--output"));
        String alias = value(args, "--alias");
        char[] storePassword = password(value(args, "--store-password-file"));
        char[] keyPassword = password(optional(args, "--key-password-file"));

        KeyStore keystore = KeyStore.getInstance(new File(keystorePath.toString()), storePassword);
        if (!keystore.containsAlias(alias)) {
            throw new IllegalStateException("alias '" + alias + "' is not in " + keystorePath);
        }
        Key key = keystore.getKey(alias, keyPassword.length == 0 ? storePassword : keyPassword);
        if (key == null) {
            throw new IllegalStateException("alias '" + alias + "' has no key in " + keystorePath);
        }

        Files.copy(keystorePath, output, StandardCopyOption.REPLACE_EXISTING);
        PrintStream out = System.out;
        out.println("Keystore OK: alias '" + alias + "' (" + key.getAlgorithm() + ")");
    }
}
