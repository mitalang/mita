//! Minimal OpenSSL-backed TLS server sockets.
//!
//! Actual TLS support is available on Linux, where the VM links `libssl`.
//! Other platforms keep the same types but return a clear platform error.

use std::rc::Rc;

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::{c_char, c_int, c_ulong, c_void, CString};
    use std::io;
    use std::net::TcpStream;
    use std::os::unix::io::AsRawFd;
    use std::sync::Once;

    #[repr(C)]
    pub struct SslCtx {
        _private: [u8; 0],
    }
    #[repr(C)]
    pub struct Ssl {
        _private: [u8; 0],
    }

    #[link(name = "ssl")]
    #[link(name = "crypto")]
    extern "C" {
        fn OPENSSL_init_ssl(opts: u64, settings: *const c_void) -> c_int;
        fn TLS_server_method() -> *const c_void;
        fn SSL_CTX_new(method: *const c_void) -> *mut SslCtx;
        fn SSL_CTX_free(ctx: *mut SslCtx);
        fn SSL_CTX_use_certificate_file(ctx: *mut SslCtx, file: *const c_char, kind: c_int) -> c_int;
        fn SSL_CTX_use_PrivateKey_file(ctx: *mut SslCtx, file: *const c_char, kind: c_int) -> c_int;
        fn SSL_CTX_check_private_key(ctx: *const SslCtx) -> c_int;
        fn SSL_new(ctx: *mut SslCtx) -> *mut Ssl;
        fn SSL_free(ssl: *mut Ssl);
        fn SSL_set_fd(ssl: *mut Ssl, fd: c_int) -> c_int;
        fn SSL_accept(ssl: *mut Ssl) -> c_int;
        fn SSL_read(ssl: *mut Ssl, buf: *mut c_void, len: c_int) -> c_int;
        fn SSL_write(ssl: *mut Ssl, buf: *const c_void, len: c_int) -> c_int;
        fn SSL_shutdown(ssl: *mut Ssl) -> c_int;
        fn ERR_get_error() -> c_ulong;
    }

    const SSL_FILETYPE_PEM: c_int = 1;
    static INIT: Once = Once::new();

    pub struct Context {
        raw: *mut SslCtx,
    }

    impl Context {
        pub fn from_files(cert: &str, key: &str) -> Result<Self, String> {
            INIT.call_once(|| unsafe {
                OPENSSL_init_ssl(0, std::ptr::null());
            });
            let method = unsafe { TLS_server_method() };
            if method.is_null() {
                return Err("TLS_server_method failed".to_string());
            }
            let raw = unsafe { SSL_CTX_new(method) };
            if raw.is_null() {
                return Err("SSL_CTX_new failed".to_string());
            }
            let context = Context { raw };
            let cert = CString::new(cert).map_err(|_| "certificate path contains NUL")?;
            let key = CString::new(key).map_err(|_| "key path contains NUL")?;
            unsafe {
                if SSL_CTX_use_certificate_file(context.raw, cert.as_ptr(), SSL_FILETYPE_PEM) != 1 {
                    return Err(format!(
                        "cannot load certificate (OpenSSL error {})",
                        ERR_get_error()
                    ));
                }
                if SSL_CTX_use_PrivateKey_file(context.raw, key.as_ptr(), SSL_FILETYPE_PEM) != 1 {
                    return Err(format!(
                        "cannot load private key (OpenSSL error {})",
                        ERR_get_error()
                    ));
                }
                if SSL_CTX_check_private_key(context.raw) != 1 {
                    return Err("certificate/private key do not match".to_string());
                }
            }
            Ok(context)
        }

        pub fn accept(&self, stream: &TcpStream) -> Result<Stream, String> {
            let ssl = unsafe { SSL_new(self.raw) };
            if ssl.is_null() {
                return Err("SSL_new failed".to_string());
            }
            let stream_clone = stream.try_clone().map_err(|err| err.to_string())?;
            if unsafe { SSL_set_fd(ssl, stream_clone.as_raw_fd()) } != 1 {
                unsafe { SSL_free(ssl) };
                return Err("SSL_set_fd failed".to_string());
            }
            if unsafe { SSL_accept(ssl) } != 1 {
                unsafe { SSL_free(ssl) };
                return Err(format!(
                    "TLS handshake failed (OpenSSL error {})",
                    unsafe { ERR_get_error() }
                ));
            }
            Ok(Stream {
                stream: stream_clone,
                ssl,
            })
        }
    }

    impl Drop for Context {
        fn drop(&mut self) {
            unsafe { SSL_CTX_free(self.raw) };
        }
    }

    pub struct Stream {
        pub stream: TcpStream,
        ssl: *mut Ssl,
    }

    impl Stream {
        pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let result = unsafe {
                SSL_read(
                    self.ssl,
                    buf.as_mut_ptr() as *mut c_void,
                    buf.len().min(i32::MAX as usize) as c_int,
                )
            };
            if result > 0 {
                Ok(result as usize)
            } else if result == 0 {
                Ok(0)
            } else {
                Err(io::Error::new(io::ErrorKind::Other, "SSL_read failed"))
            }
        }

        pub fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
            let mut written = 0usize;
            while written < data.len() {
                let result = unsafe {
                    SSL_write(
                        self.ssl,
                        data[written..].as_ptr() as *const c_void,
                        (data.len() - written).min(i32::MAX as usize) as c_int,
                    )
                };
                if result <= 0 {
                    return Err(io::Error::new(io::ErrorKind::Other, "SSL_write failed"));
                }
                written += result as usize;
            }
            Ok(())
        }

        pub fn shutdown(&mut self) {
            unsafe {
                SSL_shutdown(self.ssl);
            }
        }
    }

    impl Drop for Stream {
        fn drop(&mut self) {
            unsafe { SSL_free(self.ssl) };
        }
    }
}

#[cfg(target_os = "linux")]
pub use imp::{Context, Stream};

#[cfg(not(target_os = "linux"))]
use std::io;

#[cfg(not(target_os = "linux"))]
use std::net::TcpStream;

#[cfg(not(target_os = "linux"))]
pub struct Context;

#[cfg(not(target_os = "linux"))]
impl Context {
    pub fn from_files(_cert: &str, _key: &str) -> Result<Self, String> {
        Err("TLS is not supported on this platform in this build".to_string())
    }
    pub fn accept(&self, _stream: &TcpStream) -> Result<Stream, String> {
        Err("TLS is not supported on this platform in this build".to_string())
    }
}

#[cfg(not(target_os = "linux"))]
pub struct Stream {
    pub stream: TcpStream,
}

#[cfg(not(target_os = "linux"))]
impl Stream {
    pub fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::Other, "TLS unsupported"))
    }
    pub fn write_all(&mut self, _data: &[u8]) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Other, "TLS unsupported"))
    }
    pub fn shutdown(&mut self) {}
}

impl std::io::Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        Stream::read(self, buf)
    }
}

pub struct Listener {
    pub listener: std::net::TcpListener,
    pub context: Rc<Context>,
}
