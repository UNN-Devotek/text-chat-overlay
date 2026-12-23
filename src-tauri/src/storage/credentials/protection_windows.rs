use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    },
    core::PCWSTR,
};

use super::StoreError;

/// Encrypts for the current user.
pub fn seal(plain: &[u8]) -> Result<Vec<u8>, StoreError> {
    transform(plain, |input, output| {
        // SAFETY: Both blobs outlive the call. The system allocates the output.
        unsafe {
            CryptProtectData(
                input,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                output,
            )
        }
    })
}

pub fn open(sealed: &[u8]) -> Result<Vec<u8>, StoreError> {
    transform(sealed, |input, output| {
        // SAFETY: Both blobs outlive the call. The system allocates the output.
        unsafe {
            CryptUnprotectData(
                input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                output,
            )
        }
    })
}

fn transform(
    bytes: &[u8],
    call: impl FnOnce(&CRYPT_INTEGER_BLOB, &mut CRYPT_INTEGER_BLOB) -> windows::core::Result<()>,
) -> Result<Vec<u8>, StoreError> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len()).map_err(|_| StoreError::Protection)?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    call(&input, &mut output).map_err(|_| StoreError::Protection)?;
    if output.pbData.is_null() {
        return Err(StoreError::Protection);
    }
    // SAFETY: A successful call returns `cbData` readable bytes at `pbData`.
    let result =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    // SAFETY: The system allocated `pbData` with LocalAlloc and it is not used again.
    unsafe { LocalFree(Some(HLOCAL(output.pbData.cast()))) };
    Ok(result)
}
