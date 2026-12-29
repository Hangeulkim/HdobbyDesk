//! Hybrid session establishment for authenticated HdobbyDesk ID connections.
//! The caller signs the complete offer with the existing certified Ed25519 key.
#![forbid(unsafe_code)]
#[cfg(test)]
mod tests {
    use super::*;
    const HOST: [u8; 32] = [13; 32];
    const SEED: [u8; 32] = [25; 32];

    #[test]
    fn directional_keys_and_identity_survive_reconnect() {
        let mut last = None;
        for _ in 0..3 {
            let (msg, pending) = offer("unit", &HOST, &SEED).unwrap();
            assert_eq!(msg.len(), OFFER_LEN);
            let (ct, client, pin) = respond("unit", &HOST, &msg).unwrap();
            assert_eq!(pin, fingerprint(&SEED).unwrap());
            assert_eq!(ct.len(), RESPONSE_LEN);
            let server = pending.finish(&ct).unwrap();
            assert!(client.send == server.receive && client.receive == server.send);
            assert!(client.send != client.receive);
            if let Some((previous, fingerprint)) = last {
                assert!(client.send != previous);
                assert_eq!(pin, fingerprint);
            }
            last = Some((client.send, pin));
        }
    }

    #[test]
    fn reject_legacy_malformed_and_wrong_identity() {
        let (msg, pending) = offer("unit", &HOST, &SEED).unwrap();
        assert!(respond("unit", &HOST, &[0; 32]).is_err());
        assert!(respond("unit", &HOST, &msg[..OFFER_LEN - 1]).is_err());
        assert!(respond("other", &HOST, &msg).is_err());
        assert!(respond("unit", &[15; 32], &msg).is_err());
        for offset in [0, VERSION.len(), VERSION.len() + KEM, OFFER_LEN - SIG] {
            let mut changed = msg.clone();
            changed[offset] ^= 1;
            assert!(respond("unit", &HOST, &changed).is_err());
        }
        assert!(pending.finish(&[]).is_err());
    }

    #[test]
    fn changed_host_has_a_new_pin() {
        let pin = |seed| {
            let (msg, _) = offer("unit", &HOST, &[seed; 32]).unwrap();
            respond("unit", &HOST, &msg).unwrap().2
        };
        assert_ne!(pin(1), pin(2));
    }
}
use hkdf::Hkdf;
use ml_dsa::{KeyInit, Keypair, MlDsa65, Signature, Signer, SigningKey, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};
use x_wing::{
    Ciphertext, DecapsulationKeyRejectNonContrib, Decapsulator, Encapsulate, EncapsulationKey,
    Generate, KeyExport, TryDecapsulate,
};
use zeroize::{Zeroize, Zeroizing};

const VERSION: &[u8] = b"HdobbyDesk/ID/XWing06/MLDSA65/XSalsa20Poly1305/v3";
const VK: usize = 1952;
const SIG: usize = 3309;
const KEM: usize = x_wing::ENCAPSULATION_KEY_SIZE;
pub const OFFER_LEN: usize = VERSION.len() + KEM + VK + SIG;
pub const RESPONSE_LEN: usize = x_wing::CIPHERTEXT_SIZE;
pub const SERVER_FINISHED: &[u8] = b"hdobby-pq-v3/server/finished";

type Result<T> = std::result::Result<T, &'static str>;
pub struct Keys {
    binding: [u8; 32],
    pub send: Zeroizing<[u8; 32]>,
    pub receive: Zeroizing<[u8; 32]>,
}
pub struct Pending {
    secret: DecapsulationKeyRejectNonContrib,
    transcript: Sha256,
}

fn context(id: &str, host: &[u8; 32]) -> Sha256 {
    Sha256::new()
        .chain_update(VERSION)
        .chain_update(host)
        .chain_update((id.len() as u64).to_be_bytes())
        .chain_update(id.as_bytes())
}

fn signing_key(identity_seed: &[u8; 32]) -> Result<SigningKey<MlDsa65>> {
    let mut seed = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(None, identity_seed)
        .expand(b"HdobbyDesk/ML-DSA-65/host/v1", &mut seed[..])
        .map_err(|_| "identity derivation")?;
    SigningKey::<MlDsa65>::new_from_slice(&seed[..]).map_err(|_| "identity seed")
}

pub fn fingerprint(seed: &[u8; 32]) -> Result<[u8; 32]> {
    Ok(Sha256::digest(signing_key(seed)?.verifying_key().to_bytes()).into())
}

pub fn offer(id: &str, host: &[u8; 32], identity_seed: &[u8; 32]) -> Result<(Vec<u8>, Pending)> {
    let signer = signing_key(identity_seed)?;
    let secret = DecapsulationKeyRejectNonContrib::generate();
    let mut bytes = Vec::with_capacity(OFFER_LEN);
    bytes.extend_from_slice(VERSION);
    bytes.extend_from_slice(&secret.encapsulation_key().to_bytes());
    bytes.extend_from_slice(&signer.verifying_key().to_bytes());
    let transcript = context(id, host).chain_update(&bytes);
    let signature: Signature<MlDsa65> = signer
        .try_sign(&transcript.clone().finalize())
        .map_err(|_| "host signing")?;
    bytes.extend_from_slice(&signature.encode());
    Ok((bytes, Pending { secret, transcript }))
}

pub fn respond(id: &str, host: &[u8; 32], bytes: &[u8]) -> Result<(Vec<u8>, Keys, [u8; 32])> {
    if bytes.len() != OFFER_LEN || !bytes.starts_with(VERSION) {
        return Err("unsupported PQ handshake");
    }
    let (body, sig) = bytes.split_at(OFFER_LEN - SIG);
    let (ek, vk) = body[VERSION.len()..].split_at(KEM);
    let verifier = VerifyingKey::<MlDsa65>::new_from_slice(vk).map_err(|_| "host identity")?;
    let signature = Signature::<MlDsa65>::try_from(sig).map_err(|_| "invalid ML-DSA signature")?;
    let transcript = context(id, host).chain_update(body);
    verifier
        .verify(&transcript.clone().finalize(), &signature)
        .map_err(|_| "host authentication")?;
    let kem = EncapsulationKey::try_from(ek).map_err(|_| "invalid X-Wing key")?;
    let (ct, shared) = kem.encapsulate();
    let keys = derive(transcript, &ct, shared, false)?;
    Ok((ct.to_vec(), keys, Sha256::digest(vk).into()))
}

impl Pending {
    pub fn finish(self, response: &[u8]) -> Result<Keys> {
        let ct = <&Ciphertext>::try_from(response).map_err(|_| "invalid X-Wing response")?;
        let shared = self
            .secret
            .try_decapsulate(ct)
            .map_err(|_| "X-Wing decapsulation")?;
        derive(self.transcript, response, shared, true)
    }
}

fn derive(
    transcript: Sha256,
    ct: &[u8],
    mut shared: x_wing::SharedKey,
    server: bool,
) -> Result<Keys> {
    let salt = transcript.chain_update(ct).finalize();
    let hk = Hkdf::<Sha256>::new(Some(&salt), &shared);
    shared.as_mut_slice().zeroize();
    let mut up = Zeroizing::new([0u8; 32]);
    let mut down = Zeroizing::new([0u8; 32]);
    hk.expand(b"client to host", &mut up[..])
        .map_err(|_| "upstream key")?;
    hk.expand(b"host to client", &mut down[..])
        .map_err(|_| "downstream key")?;
    let (send, receive) = if server { (down, up) } else { (up, down) };
    Ok(Keys { send, receive, binding: salt.into() })
}

// The fingerprint covers the complete public identity, including the optional
// platform key. Removing or substituting either key changes the pinned value.
pub fn device_pin(ml: &[u8; 32], platform: &[u8]) -> [u8; 32] {
    Sha256::new().chain_update(b"HdobbyDesk/device/v3").chain_update(ml)
        .chain_update(platform).finalize().into()
}

/// Only use after verify_device has verified the full proof.
pub fn has_platform_proof(proof: &[u8]) -> bool {
    proof.len() == VK + SIG + 65 + 64
}

impl Keys {
    fn challenge(&self, host: bool, pin: &[u8; 32]) -> [u8; 32] {
        Sha256::new().chain_update(b"HdobbyDesk/proof/v3")
            .chain_update([host as u8]).chain_update(self.binding)
            .chain_update(pin).finalize().into()
    }

    pub fn prove(&self, host: bool, seed: &[u8; 32], platform: &[u8]) -> Result<(Vec<u8>, [u8; 32])> {
        let signer = signing_key(seed)?;
        let vk = signer.verifying_key().to_bytes();
        let pin = device_pin(&Sha256::digest(&vk).into(), platform);
        let challenge = self.challenge(host, &pin);
        let sig: Signature<MlDsa65> = signer.try_sign(&challenge).map_err(|_| "device signing")?;
        let mut proof = Vec::from(vk.as_slice());
        proof.extend_from_slice(&sig.encode());
        proof.extend_from_slice(platform);
        Ok((proof, challenge))
    }

    pub fn verify_device(&self, host: bool, proof: &[u8]) -> Result<([u8; 32], [u8; 32])> {
        if proof.len() != VK + SIG && proof.len() != VK + SIG + 65 + 64 {
            return Err("invalid device proof length");
        }
        let (vk, rest) = proof.split_at(VK);
        let (sig, extra) = rest.split_at(SIG);
        let (platform, signature) = extra.split_at(if extra.is_empty() { 0 } else { 65 });
        let ml = Sha256::digest(vk).into();
        let pin = device_pin(&ml, platform);
        let challenge = self.challenge(host, &pin);
        let key = VerifyingKey::<MlDsa65>::new_from_slice(vk).map_err(|_| "device identity")?;
        let signed = Signature::<MlDsa65>::try_from(sig).map_err(|_| "device signature")?;
        key.verify(&challenge, &signed).map_err(|_| "invalid device proof")?;
        if !platform.is_empty() {
            ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_FIXED, platform)
                .verify(&challenge, signature).map_err(|_| "invalid platform proof")?;
        }
        Ok((pin, ml))
    }
}

#[test]
fn device_proof_is_session_and_role_bound() {
    let (offer_bytes, pending) = offer("peer", &[1; 32], &[2; 32]).unwrap();
    let (ct, client, _) = respond("peer", &[1; 32], &offer_bytes).unwrap();
    let host = pending.finish(&ct).unwrap();
    let (proof, _) = client.prove(false, &[3; 32], &[]).unwrap();
    let expected = device_pin(&fingerprint(&[3; 32]).unwrap(), &[]);
    assert_eq!(host.verify_device(false, &proof).unwrap().0, expected);
    assert!(host.verify_device(true, &proof).is_err());
    let (_, next, _) = respond("peer", &[1; 32], &offer_bytes).unwrap();
    assert!(next.verify_device(false, &proof).is_err());
    let (other, _) = client.prove(false, &[4; 32], &[]).unwrap();
    assert_ne!(host.verify_device(false, &other).unwrap().0, expected);
}
