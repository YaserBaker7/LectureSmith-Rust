use base64::{engine::general_purpose::STANDARD as B64, Engine};

/// Same DPAPI entropy as original LectureSmith so one-time import decrypts existing API key seamlessly!
const ENTROPY: &[u8] = b"LectureSmith.ApiKey.v1";

pub fn protect_secret(plaintext: &str) -> String {
    if plaintext.is_empty() {
        return String::new();
    }

    #[cfg(windows)]
    {
        match dpapi_protect(plaintext.as_bytes()) {
            Ok(bytes) => B64.encode(bytes),
            Err(_) => B64.encode(plaintext.as_bytes()),
        }
    }

    #[cfg(not(windows))]
    {
        B64.encode(plaintext.as_bytes())
    }
}

pub fn unprotect_secret(protected: &str) -> String {
    let trimmed = protected.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let Ok(bytes) = B64.decode(trimmed) else {
        return String::new();
    };

    #[cfg(windows)]
    {
        match dpapi_unprotect(&bytes) {
            Ok(plain) => String::from_utf8(plain).unwrap_or_default(),
            Err(_) => String::new(),
        }
    }

    #[cfg(not(windows))]
    {
        String::from_utf8(bytes).unwrap_or_default()
    }
}

#[cfg(windows)]
fn dpapi_protect(data: &[u8]) -> Result<Vec<u8>, ()> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};

    let mut data_buf = data.to_vec();
    let mut entropy_buf = ENTROPY.to_vec();

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: data_buf.len() as u32,
        pbData: data_buf.as_mut_ptr(),
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy_buf.len() as u32,
        pbData: entropy_buf.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    unsafe {
        let ok = CryptProtectData(
            &in_blob,
            windows::core::PCWSTR::null(),
            Some(&entropy_blob),
            None,
            None,
            0,
            &mut out_blob,
        );
        if ok.is_err() || out_blob.pbData.is_null() {
            return Err(());
        }

        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let result = slice.to_vec();
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
        Ok(result)
    }
}

#[cfg(windows)]
fn dpapi_unprotect(data: &[u8]) -> Result<Vec<u8>, ()> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};

    let mut data_buf = data.to_vec();
    let mut entropy_buf = ENTROPY.to_vec();

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: data_buf.len() as u32,
        pbData: data_buf.as_mut_ptr(),
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy_buf.len() as u32,
        pbData: entropy_buf.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    unsafe {
        let ok = CryptUnprotectData(
            &in_blob,
            None,
            Some(&entropy_blob),
            None,
            None,
            0,
            &mut out_blob,
        );
        if ok.is_err() || out_blob.pbData.is_null() {
            return Err(());
        }

        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let result = slice.to_vec();
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_secret_protector_round_trips() {
        let secret = "AIzaSy-test-key-12345";
        let protected = protect_secret(secret);
        assert_ne!(secret, protected);
        assert_eq!(secret, unprotect_secret(&protected));
    }
}
