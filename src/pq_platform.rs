//! Current-user TPM signing key. Never substitute the software provider.
use hbb_common::{anyhow::anyhow, bail, ResultType};
use sha2::{Digest, Sha256};
use std::ptr::null;
use windows_sys::Win32::Security::Cryptography::*;

#[derive(Default)]
struct Handle(usize);
impl Drop for Handle {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe { NCryptFreeObject(self.0); }
        }
    }
}

fn check(status: i32) -> ResultType<()> {
    if status != 0 {
        return Err(anyhow!("TPM operation failed ({status:#x}). Check Windows TPM availability."));
    }
    Ok(())
}

pub struct Platform {
    key: Handle,
    _provider: Handle,
    pub public: [u8; 65],
}

impl Platform {
    pub fn open() -> ResultType<Self> {
        let mut provider = Handle::default();
        let mut key = Handle::default();
        let name = windows_sys::core::w!("HdobbyDesk.PeerProof.v3");
        // SAFETY: handles start empty, and all buffers outlive the synchronous calls.
        unsafe {
            check(NCryptOpenStorageProvider(&mut provider.0, MS_PLATFORM_CRYPTO_PROVIDER, 0))?;
            let status = NCryptOpenKey(provider.0, &mut key.0, name, 0, NCRYPT_SILENT_FLAG);
            if status as u32 == 0x80090016 { // NTE_BAD_KEYSET
                check(NCryptCreatePersistedKey(provider.0, &mut key.0,
                    BCRYPT_ECDSA_P256_ALGORITHM, name, 0, 0))?;
                check(NCryptFinalizeKey(key.0, NCRYPT_SILENT_FLAG))?;
            } else {
                check(status)?;
            }
            let mut policy = [0u8; 4];
            let mut n = 0;
            check(NCryptGetProperty(key.0, NCRYPT_EXPORT_POLICY_PROPERTY,
                policy.as_mut_ptr(), 4, &mut n, 0))?;
            if n != 4 || u32::from_le_bytes(policy) != 0 {
                bail!("Expected a non-exportable TPM key");
            }
            let mut blob = [0u8; 72];
            check(NCryptExportKey(key.0, 0, BCRYPT_ECCPUBLIC_BLOB, null(),
                blob.as_mut_ptr(), blob.len() as u32, &mut n, NCRYPT_SILENT_FLAG))?;
            if n != 72 || &blob[..4] != b"ECS1" || blob[4..8] != 32u32.to_le_bytes() {
                bail!("Invalid TPM public key");
            }
            let mut public = [4u8; 65];
            public[1..].copy_from_slice(&blob[8..]);
            Ok(Self { key, _provider: provider, public })
        }
    }

    pub fn sign(&self, challenge: &[u8; 32]) -> ResultType<[u8; 64]> {
        let digest = Sha256::digest(challenge);
        let mut signature = [0u8; 64];
        let mut n = 0;
        // SAFETY: the owned key remains open and both buffers are fixed size.
        unsafe {
            check(NCryptSignHash(self.key.0, null(), digest.as_ptr(), 32,
                signature.as_mut_ptr(), 64, &mut n, NCRYPT_SILENT_FLAG))?;
        }
        if n != 64 { bail!("Invalid TPM signature size"); }
        Ok(signature)
    }
}
