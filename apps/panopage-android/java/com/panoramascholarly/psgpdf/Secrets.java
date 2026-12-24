package com.panoramascholarly.psgpdf;

import android.content.Context;
import android.content.SharedPreferences;
import android.os.Build;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;
import org.json.JSONObject;

/**
 * API keys the user typed, encrypted with a key that never leaves Android's keystore. The keystore makes
 * such keys from Android 6; on Android 5 nothing is kept, and the interface keeps the API key for this
 * start only and says so.
 */
final class Secrets {
    private static final String STORE = "AndroidKeyStore";
    private static final String KEY = "panopage-secrets";
    private static final String CIPHER = "AES/GCM/NoPadding";
    private static final int NONCE = 12;

    private Secrets() {}

    private static SharedPreferences kept(Context context) {
        return context.getSharedPreferences("secrets", Context.MODE_PRIVATE);
    }

    private static synchronized SecretKey key() throws GeneralSecurityException, IOException {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M) throw new GeneralSecurityException("Android 5 has no safe place for a key");
        KeyStore store = KeyStore.getInstance(STORE);
        store.load(null);
        SecretKey key = (SecretKey) store.getKey(KEY, null);
        if (key != null) return key;
        KeyGenerator make = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE);
        make.init(new KeyGenParameterSpec.Builder(KEY, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());
        return make.generateKey();
    }

    static void save(Context context, String id, String secret) throws GeneralSecurityException, IOException {
        Cipher cipher = Cipher.getInstance(CIPHER);
        cipher.init(Cipher.ENCRYPT_MODE, key()); // The keystore chooses a fresh 12-byte nonce.
        byte[] nonce = cipher.getIV();
        byte[] sealed = cipher.doFinal(secret.getBytes(StandardCharsets.UTF_8));
        byte[] both = Arrays.copyOf(nonce, nonce.length + sealed.length);
        System.arraycopy(sealed, 0, both, nonce.length, sealed.length);
        if (!kept(context).edit().putString(id, Base64.encodeToString(both, Base64.NO_WRAP)).commit()) {
            throw new IOException("the key couldn't be kept");
        }
    }

    static Object load(Context context, String id) throws GeneralSecurityException, IOException {
        String kept = kept(context).getString(id, null);
        if (kept == null) return JSONObject.NULL;
        byte[] both = Base64.decode(kept, Base64.NO_WRAP);
        Cipher cipher = Cipher.getInstance(CIPHER);
        cipher.init(Cipher.DECRYPT_MODE, key(), new GCMParameterSpec(128, both, 0, NONCE));
        return new String(cipher.doFinal(both, NONCE, both.length - NONCE), StandardCharsets.UTF_8);
    }

    static void delete(Context context, String id) {
        kept(context).edit().remove(id).apply();
    }
}
