use std::io;

#[cfg(windows)]
mod windows {
    use std::{ffi::c_void, io, ptr, slice};

    #[repr(C)]
    struct Blob {
        size: u32,
        data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            input: *const Blob,
            description: *const u16,
            entropy: *const Blob,
            reserved: *mut c_void,
            prompt: *const c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
        fn CryptUnprotectData(
            input: *const Blob,
            description: *mut *mut u16,
            entropy: *const Blob,
            reserved: *mut c_void,
            prompt: *const c_void,
            flags: u32,
            output: *mut Blob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }

    struct Output(Blob);

    impl Drop for Output {
        fn drop(&mut self) {
            if !self.0.data.is_null() {
                // DPAPI allocated this mutable buffer with LocalAlloc. Wipe it before release.
                unsafe {
                    for index in 0..self.0.size as usize {
                        ptr::write_volatile(self.0.data.add(index), 0);
                    }
                    LocalFree(self.0.data.cast());
                }
            }
        }
    }

    pub fn transform(bytes: &[u8], protect: bool) -> io::Result<Vec<u8>> {
        const NO_UI: u32 = 1;
        if bytes.is_empty() || bytes.len() > 16_384 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Некорректный размер секрета",
            ));
        }
        let input = Blob {
            size: bytes.len() as u32,
            data: bytes.as_ptr().cast_mut(),
        };
        let mut output = Output(Blob {
            size: 0,
            data: ptr::null_mut(),
        });
        // The source slice lives through the call. The output owner releases the Windows allocation.
        let result = unsafe {
            if protect {
                CryptProtectData(
                    &input,
                    ptr::null(),
                    ptr::null(),
                    ptr::null_mut(),
                    ptr::null(),
                    NO_UI,
                    &mut output.0,
                )
            } else {
                CryptUnprotectData(
                    &input,
                    ptr::null_mut(),
                    ptr::null(),
                    ptr::null_mut(),
                    ptr::null(),
                    NO_UI,
                    &mut output.0,
                )
            }
        };
        if result == 0 {
            return Err(io::Error::last_os_error());
        }
        if output.0.data.is_null() || output.0.size == 0 || output.0.size > 16_384 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Некорректный ответ DPAPI",
            ));
        }
        // Windows returned a readable allocation of the reported length.
        Ok(unsafe { slice::from_raw_parts(output.0.data, output.0.size as usize) }.to_vec())
    }
}

pub fn protect(bytes: &[u8]) -> io::Result<Vec<u8>> {
    transform(bytes, true)
}

pub fn unprotect(bytes: &[u8]) -> io::Result<Vec<u8>> {
    transform(bytes, false)
}

#[cfg(windows)]
use windows::transform;

#[cfg(not(windows))]
fn transform(_: &[u8], _: bool) -> io::Result<Vec<u8>> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "DPAPI доступен только в Windows",
    ))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn dpapi_round_trip_and_tamper_rejection() -> io::Result<()> {
        let plain = b"nexora-unit-test-secret";
        let mut protected = protect(plain)?;
        assert_ne!(&protected, plain);
        assert_eq!(unprotect(&protected)?, plain);
        let index = protected.len() / 2;
        protected[index] ^= 1;
        assert!(unprotect(&protected).is_err());
        Ok(())
    }
}
