//! Same wire format as the Windows platform proof. Only public data crosses FFI.
use hbb_common::{anyhow::anyhow, bail, ResultType};

pub struct Platform {
    pub public: [u8; 65],
}

impl Platform {
    pub fn open() -> ResultType<Self> {
        let public: [u8; 65] = invoke(&[])?.try_into()
            .map_err(|_| anyhow!("Invalid device public key length"))?;
        p256::PublicKey::from_sec1_bytes(&public).map_err(|_| anyhow!("Invalid P-256 point"))?;
        Ok(Self { public })
    }

    pub fn sign(&self, challenge: &[u8; 32]) -> ResultType<[u8; 64]> {
        use p256::ecdsa::{signature::Verifier, Signature, VerifyingKey};
        let signature = Signature::from_der(&invoke(challenge)?)
            .map_err(|_| anyhow!("Invalid hardware signature"))?;
        VerifyingKey::from_sec1_bytes(&self.public)
            .and_then(|key| key.verify(challenge, &signature))
            .map_err(|_| anyhow!("Device key changed during authentication"))?;
        Ok(signature.to_bytes().into())
    }
}

#[cfg(target_os = "macos")]
fn invoke(input: &[u8]) -> ResultType<Vec<u8>> {
    #[link(name = "Security", kind = "framework")]
    extern "C" {
        fn hdobby_enclave(input: *const u8, size: usize, output: *mut u8, capacity: usize) -> usize;
    }
    let mut bytes = [0u8; 80];
    // SAFETY: the native method copies at most capacity bytes synchronously.
    let len = unsafe { hdobby_enclave(input.as_ptr(), input.len(), bytes.as_mut_ptr(), bytes.len()) };
    if len == 0 || len > bytes.len() { bail!("Secure Enclave key unavailable. Check app signing and Keychain access."); }
    Ok(bytes[..len].to_vec())
}

#[cfg(target_os = "android")]
use android::invoke;

#[cfg(target_os = "android")]
mod android {
    use super::*;
    use jni::{objects::{GlobalRef, JByteArray, JObject, JValue}, JNIEnv, JavaVM};
    use std::sync::OnceLock;
    static BRIDGE: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

    #[no_mangle]
    pub extern "system" fn Java_com_hdobby_hdobbydesk_DeviceProof_bindNative(
        env: JNIEnv, obj: JObject,
    ) {
        if let (Ok(vm), Ok(global)) = (env.get_java_vm(), env.new_global_ref(obj)) {
            let _ = BRIDGE.set((vm, global));
        }
    }

    pub(super) fn invoke(input: &[u8]) -> ResultType<Vec<u8>> {
        let (vm, obj) = BRIDGE.get().ok_or_else(|| anyhow!("Keystore bridge unavailable"))?;
        let mut env = vm.attach_current_thread()?;
        let result = env.with_local_frame(8, |env| -> jni::errors::Result<Vec<u8>> {
            let request = env.byte_array_from_slice(input)?;
            let response = env.call_method(obj.as_obj(), "perform", "([B)[B",
                &[JValue::Object(&request)])?.l()?;
            env.convert_byte_array(JByteArray::from(response))
        });
        if env.exception_check()? {
            env.exception_clear()?;
            bail!("Hardware-backed Android Keystore key unavailable");
        }
        Ok(result?)
    }
}
