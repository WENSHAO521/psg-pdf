//! CMS EnvelopedData (RFC 5652 §6) for certificate security (ISO 32000-2 §7.6.5): content
//! encrypted with AES-256-CBC under a fresh key, that key encrypted for each recipient's RSA
//! public key with RSAES-PKCS1-v1_5 (RFC 8017 §7.2), the key transport public-key security
//! handlers use. Only recipients with RSA keys can be addressed this way.

use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockModeEncrypt, KeyIvInit};
use rsa::{BoxedUint, PublicKey as RsaKey};
use zeroize::Zeroizing;

use crate::der::{self, tag};
use crate::{Certificate, PublicKey, SignError};

const OID_ENVELOPED_DATA: &str = "1.2.840.113549.1.7.3";
const OID_DATA: &str = "1.2.840.113549.1.7.1";
const OID_RSA_ENCRYPTION: &str = "1.2.840.113549.1.1.1";
const OID_AES256_CBC: &str = "2.16.840.1.101.3.4.1.42";

/// The largest RSA modulus accepted, in bytes (16,384 bits): a certificate is input, and the
/// public-key operation's cost grows with it.
const MAX_MODULUS: usize = 2048;

/// Whether `cert` can be a recipient: it carries an RSA public key of a usable size.
pub fn can_receive(cert: &Certificate) -> bool {
    matches!(&cert.public_key, PublicKey::Rsa { n, .. } if (64..=MAX_MODULUS).contains(&trim(n).len()))
}

fn trim(b: &[u8]) -> &[u8] {
    b.get(b.iter().position(|x| *x != 0).unwrap_or(b.len())..).unwrap_or_default()
}

/// The RSAES-PKCS1-v1_5 encoded message (RFC 8017 §7.2.1) of `k` bytes: `0x00 0x02`, at least
/// eight random non-zero bytes, `0x00`, then `message`.
fn pkcs1_pad(k: usize, message: &[u8], fill: &mut dyn FnMut(&mut [u8]) -> Result<(), String>) -> Result<Zeroizing<Vec<u8>>, SignError> {
    if message.len() + 11 > k {
        return Err(SignError::Crypto("the recipient's RSA key is too small".into()));
    }
    let mut em = Zeroizing::new(vec![0u8; k]);
    let ps_len = k - 3 - message.len();
    if let Some(b) = em.get_mut(1) {
        *b = 2;
    }
    {
        let ps = em.get_mut(2..2 + ps_len).ok_or_else(|| SignError::Crypto("padding".into()))?;
        fill(ps).map_err(|e| SignError::Crypto(format!("no randomness: {e}")))?;
        // Each zero byte is drawn again until none is left: PS must have no zero.
        let mut rounds = 0;
        while let Some(i) = ps.iter().position(|b| *b == 0) {
            let mut one = [0u8; 1];
            fill(&mut one).map_err(|e| SignError::Crypto(format!("no randomness: {e}")))?;
            if let Some(b) = ps.get_mut(i) {
                *b = one[0];
            }
            rounds += 1;
            if rounds > 100_000 {
                return Err(SignError::Crypto("no usable randomness".into()));
            }
        }
    }
    em.get_mut(3 + ps_len..).ok_or_else(|| SignError::Crypto("padding".into()))?.copy_from_slice(message);
    Ok(em)
}

/// RSAES-PKCS1-v1_5 encryption of `message` for the key (`n`, `e`).
fn rsa_pkcs1_encrypt(n: &[u8], e: &[u8], message: &[u8], fill: &mut dyn FnMut(&mut [u8]) -> Result<(), String>) -> Result<Vec<u8>, SignError> {
    let (n, e) = (trim(n), trim(e));
    let k = n.len();
    if k > MAX_MODULUS {
        return Err(SignError::Crypto("the recipient's RSA key is too large".into()));
    }
    let em = pkcs1_pad(k, message, fill)?;
    let key = RsaKey::new(BoxedUint::from_be_slice_vartime(n), BoxedUint::from_be_slice_vartime(e))
        .map_err(|e| SignError::Malformed(format!("RSA key: {e}")))?;
    let c = rsa::hazmat::rsa_encrypt(&key, &BoxedUint::from_be_slice_vartime(&em)).map_err(|e| SignError::Crypto(format!("RSA: {e}")))?;
    let bytes = c.to_be_bytes();
    let mut out = vec![0u8; k.saturating_sub(bytes.len())];
    out.extend_from_slice(bytes.get(bytes.len().saturating_sub(k)..).unwrap_or_default());
    Ok(out)
}

/// A DER `ContentInfo` holding an `EnvelopedData` of `content` for every certificate in
/// `recipients`. `fill` supplies secure random bytes (the content key, the IV and the RSA
/// padding). Fails when there is no recipient or one has no usable RSA key.
pub fn enveloped_data(
    recipients: &[Certificate],
    content: &[u8],
    fill: &mut dyn FnMut(&mut [u8]) -> Result<(), String>,
) -> Result<Vec<u8>, SignError> {
    if recipients.is_empty() {
        return Err(SignError::Crypto("no recipient".into()));
    }
    let mut cek = Zeroizing::new([0u8; 32]);
    let mut iv = [0u8; 16];
    fill(&mut cek[..]).map_err(|e| SignError::Crypto(format!("no randomness: {e}")))?;
    fill(&mut iv).map_err(|e| SignError::Crypto(format!("no randomness: {e}")))?;
    let mut infos = Vec::with_capacity(recipients.len());
    for cert in recipients {
        let PublicKey::Rsa { n, e } = &cert.public_key else {
            return Err(SignError::Unsupported(format!("{} has no RSA key, which certificate security needs", cert.subject.display_name())));
        };
        let encrypted_key = rsa_pkcs1_encrypt(n, e, &cek[..], fill)?;
        let issuer_and_serial = der::seq(&[&cert.issuer.raw, &der::tlv(tag::INTEGER, &cert.serial)]);
        let alg = der::algorithm(OID_RSA_ENCRYPTION, Some(&der::null()));
        infos.push(der::seq(&[&der::int(0), &issuer_and_serial, &alg, &der::octets(&encrypted_key)]));
    }
    let refs: Vec<&[u8]> = infos.iter().map(Vec::as_slice).collect();
    let body = cbc::Encryptor::<aes::Aes256>::new_from_slices(&cek[..], &iv)
        .map_err(|_| SignError::Crypto("AES key".into()))?
        .encrypt_padded_vec::<Pkcs7>(content);
    let content_alg = der::algorithm(OID_AES256_CBC, Some(&der::octets(&iv)));
    // encryptedContent [0] IMPLICIT OCTET STRING: primitive, context tag 0.
    let encrypted_content_info = der::seq(&[&der::oid(OID_DATA), &content_alg, &der::tlv(0x80, &body)]);
    let enveloped = der::seq(&[&der::int(0), &der::set_of(&refs), &encrypted_content_info]);
    Ok(der::seq(&[&der::oid(OID_ENVELOPED_DATA), &der::explicit(0, &enveloped)]))
}

/// The content of a certificate-security envelope addressed to `id` (a DER `ContentInfo` of
/// `EnvelopedData`): the content key is decrypted with the digital ID's RSA key, then the content
/// with it. `None` when no recipient of the envelope is `id`'s certificate; an error when it is
/// but the envelope can't be read or decrypted.
#[cfg(not(target_arch = "wasm32"))]
pub fn open_envelope(envelope: &[u8], id: &crate::DigitalId) -> Result<Option<Zeroizing<Vec<u8>>>, SignError> {
    use crate::der::Tlv;
    use cbc::cipher::BlockModeDecrypt;
    let info = Tlv::parse_all_ber(envelope)?.expect(tag::SEQUENCE, "ContentInfo")?.children()?;
    let [kind, body, ..] = info.as_slice() else { return Err(SignError::Malformed("ContentInfo".into())) };
    if kind.oid()? != OID_ENVELOPED_DATA {
        return Err(SignError::Malformed("not an enveloped-data envelope".into()));
    }
    let enveloped = body.inner()?.expect(tag::SEQUENCE, "EnvelopedData")?.children()?;
    // version, [0] originatorInfo (optional), recipientInfos, encryptedContentInfo, …
    let mut parts = enveloped.iter().skip(1).filter(|t| t.tag != tag::ctx(0));
    let (Some(recipients), Some(content_info)) = (parts.next(), parts.next()) else { return Err(SignError::Malformed("EnvelopedData".into())) };
    let me = &id.certificate;
    let mut encrypted_key = None;
    for r in recipients.expect(tag::SET, "recipientInfos")?.children()? {
        if r.tag != tag::SEQUENCE {
            continue; // not a key-transport recipient
        }
        let fields = r.children()?;
        let Some(rid) = fields.get(1) else { continue };
        let ours = if rid.tag == tag::SEQUENCE {
            let ias = rid.children()?;
            matches!(ias.as_slice(), [issuer, serial, ..] if issuer.raw == me.issuer.raw.as_slice() && serial.value == me.serial.as_slice())
        } else {
            // [0] subjectKeyIdentifier
            me.subject_key_id.as_deref().is_some_and(|ski| rid.value == ski)
        };
        if ours {
            encrypted_key = fields.get(3).map(|k| k.octets("encryptedKey")).transpose()?.map(|k| k.to_vec());
            break;
        }
    }
    let Some(encrypted_key) = encrypted_key else { return Ok(None) };
    let key = aws_lc_rs::rsa::PrivateDecryptingKey::from_pkcs8(id.key.pkcs8())
        .map_err(|_| SignError::Unsupported("this digital ID's key can't decrypt (certificate security needs an RSA key)".into()))?;
    let key = aws_lc_rs::rsa::Pkcs1PrivateDecryptingKey::new(key).map_err(|_| SignError::Crypto("RSA key".into()))?;
    let mut cek = Zeroizing::new(vec![0u8; key.min_output_size()]);
    let cek_len =
        key.decrypt(&encrypted_key, &mut cek).map_err(|_| SignError::Crypto("the content key can't be decrypted with this digital ID".into()))?.len();
    cek.truncate(cek_len);
    let ci = content_info.expect(tag::SEQUENCE, "EncryptedContentInfo")?.children()?;
    let [_, alg, rest @ ..] = ci.as_slice() else { return Err(SignError::Malformed("EncryptedContentInfo".into())) };
    let alg = alg.children()?;
    let [alg_oid, iv, ..] = alg.as_slice() else { return Err(SignError::Malformed("content encryption algorithm".into())) };
    let body = match rest.first() {
        // [0] IMPLICIT OCTET STRING, primitive or (BER) constructed of segments.
        Some(t) if t.tag == 0x80 => t.value.to_vec(),
        Some(t) if t.tag == 0xA0 => {
            t.children()?.iter().map(|s| s.octets("encryptedContent").map(|o| o.to_vec())).collect::<Result<Vec<_>, _>>()?.concat()
        }
        _ => return Err(SignError::Malformed("encryptedContent".into())),
    };
    let iv = iv.octets("IV")?;
    let wrong = || SignError::Crypto("the envelope's content can't be decrypted".into());
    let content = match alg_oid.oid()?.as_str() {
        OID_AES256_CBC => cbc::Decryptor::<aes::Aes256>::new_from_slices(&cek, &iv).map_err(|_| wrong())?.decrypt_padded_vec::<Pkcs7>(&body),
        "2.16.840.1.101.3.4.1.2" => {
            cbc::Decryptor::<aes::Aes128>::new_from_slices(&cek, &iv).map_err(|_| wrong())?.decrypt_padded_vec::<Pkcs7>(&body)
        }
        "1.2.840.113549.3.7" => cbc::Decryptor::<des::TdesEde3>::new_from_slices(&cek, &iv).map_err(|_| wrong())?.decrypt_padded_vec::<Pkcs7>(&body),
        other => return Err(SignError::Unsupported(format!("content encryption {other}"))),
    }
    .map_err(|_| wrong())?;
    Ok(Some(Zeroizing::new(content)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_has_no_zero_and_the_message_comes_last() {
        let mut counter = 0u8;
        let mut fill = |b: &mut [u8]| {
            for x in b.iter_mut() {
                // Every 7th byte is zero, which must be drawn again.
                counter = counter.wrapping_add(1);
                *x = if counter.is_multiple_of(7) { 0 } else { counter };
            }
            Ok(())
        };
        let em = pkcs1_pad(128, b"secret key bytes", &mut fill).unwrap();
        assert_eq!(em.len(), 128);
        assert_eq!(&em[..2], &[0, 2]);
        let sep = em[2..].iter().position(|b| *b == 0).unwrap() + 2;
        assert!(sep >= 10, "at least eight padding bytes");
        assert_eq!(&em[sep + 1..], b"secret key bytes");
        assert!(pkcs1_pad(20, &[0u8; 32], &mut fill).is_err(), "a key too small for the message");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn an_envelope_opens_with_its_recipients_digital_id_only() {
        let p12 = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/rsa-aes.p12")).unwrap();
        let rsa = crate::pkcs12::open(&p12, "test").unwrap();
        let p12 = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/ec-p256.p12")).unwrap();
        let ec = crate::pkcs12::open(&p12, "test").unwrap();
        assert!(can_receive(&rsa.certificate) && !can_receive(&ec.certificate));
        let mut fill = |b: &mut [u8]| getrandom::fill(b).map_err(|e| e.to_string());
        let content = b"twenty-byte seed....\xff\xff\xf0\xc4";
        let envelope = enveloped_data(std::slice::from_ref(&rsa.certificate), content, &mut fill).unwrap();
        assert_eq!(open_envelope(&envelope, &rsa).unwrap().as_deref().map(Vec::as_slice), Some(&content[..]));
        assert_eq!(open_envelope(&envelope, &ec).unwrap(), None, "not addressed to the other ID");
        assert!(enveloped_data(std::slice::from_ref(&ec.certificate), content, &mut fill).is_err(), "an EC certificate can't receive");
        assert!(enveloped_data(&[], content, &mut fill).is_err());
    }
}
