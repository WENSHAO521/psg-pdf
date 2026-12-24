package org.rustls.platformverifier;

import android.content.Context;
import android.net.http.X509TrustManagerExtensions;
import java.io.ByteArrayInputStream;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.security.cert.CertificateException;
import java.security.cert.CertificateExpiredException;
import java.security.cert.CertificateFactory;
import java.security.cert.CertificateNotYetValidException;
import java.security.cert.X509Certificate;
import java.util.Arrays;
import java.util.Collections;
import java.util.Date;
import java.util.List;
import javax.net.ssl.TrustManager;
import javax.net.ssl.TrustManagerFactory;
import javax.net.ssl.X509TrustManager;

/**
 * Whether Android trusts a server's certificate. The Rust crate rustls-platform-verifier, which all of
 * Panopage's connections go through, looks this class and method up by name. This is Panopage's own, in
 * place of the crate's Kotlin one, which would bring in the Kotlin library.
 *
 * <p>Android's trust manager decides, as for any app: the system's authorities and the app's network
 * security settings. It doesn't ask whether a certificate was revoked, and neither does this.
 */
final class CertificateVerifier {
    private static X509TrustManagerExtensions trust;

    private CertificateVerifier() {}

    private static synchronized X509TrustManagerExtensions trust() throws GeneralSecurityException {
        if (trust == null) {
            TrustManagerFactory factory = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
            factory.init((KeyStore) null); // The system's authorities.
            for (TrustManager manager : factory.getTrustManagers()) {
                if (manager instanceof X509TrustManager) {
                    trust = new X509TrustManagerExtensions((X509TrustManager) manager);
                    break;
                }
            }
        }
        if (trust == null) throw new GeneralSecurityException("no trust manager");
        return trust;
    }

    /** Called from Rust; the host name is also checked there. {@code millis} is the time now. */
    static VerificationResult verifyCertificateChain(Context context, String server, String authType, String[] allowedUses, byte[] ocsp,
            long millis, byte[][] encoded) {
        X509Certificate[] chain = new X509Certificate[encoded.length];
        try {
            CertificateFactory factory = CertificateFactory.getInstance("X.509");
            for (int i = 0; i < encoded.length; i++) {
                chain[i] = (X509Certificate) factory.generateCertificate(new ByteArrayInputStream(encoded[i]));
            }
        } catch (CertificateException e) {
            return new VerificationResult(VerificationResult.INVALID_ENCODING, e.toString());
        }
        try {
            chain[0].checkValidity(new Date(millis));
            // A certificate that lists what it is for must list this; one with no list is for everything.
            List<String> uses = chain[0].getExtendedKeyUsage();
            if (uses != null && Collections.disjoint(uses, Arrays.asList(allowedUses))) {
                return new VerificationResult(VerificationResult.INVALID_EXTENSION, "not a server's certificate");
            }
        } catch (CertificateExpiredException | CertificateNotYetValidException e) {
            return new VerificationResult(VerificationResult.EXPIRED, e.toString());
        } catch (CertificateException e) {
            return new VerificationResult(VerificationResult.INVALID_ENCODING, e.toString());
        }
        X509TrustManagerExtensions manager;
        try {
            manager = trust();
        } catch (GeneralSecurityException e) {
            return new VerificationResult(VerificationResult.UNAVAILABLE, e.toString());
        }
        try {
            manager.checkServerTrusted(chain, authType, server);
            return new VerificationResult(VerificationResult.OK, null);
        } catch (CertificateException | RuntimeException e) {
            // Conscrypt throws IllegalArgumentException for some malformed chains.
            return new VerificationResult(VerificationResult.UNKNOWN_CERTIFICATE, e.toString());
        }
    }
}
