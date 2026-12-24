//! Withheld Nouns: puzzle generator, solver and hints.

pub mod api;
pub mod generate;
pub mod puzzle;
pub mod rng;
pub mod solve;
pub mod text;

/// The WebAssembly side: write a request into the buffer, call, read the answer from it.
#[cfg(target_arch = "wasm32")]
mod wasm {
    use std::sync::Mutex;

    static BUFFER: Mutex<Vec<u8>> = Mutex::new(Vec::new());

    /// Makes room for a request and returns where to write it.
    #[no_mangle]
    pub extern "C" fn reserve(len: usize) -> *mut u8 {
        let mut buffer = BUFFER.lock().unwrap_or_else(|e| e.into_inner());
        buffer.clear();
        buffer.resize(len, 0);
        buffer.as_mut_ptr()
    }

    /// Answers the request in the buffer and returns the length of the answer.
    #[no_mangle]
    pub extern "C" fn call() -> usize {
        let mut buffer = BUFFER.lock().unwrap_or_else(|e| e.into_inner());
        let answer = crate::api::handle(&String::from_utf8_lossy(&buffer));
        *buffer = answer.into_bytes();
        buffer.len()
    }

    /// Where the answer starts.
    #[no_mangle]
    pub extern "C" fn answer() -> *const u8 {
        BUFFER.lock().unwrap_or_else(|e| e.into_inner()).as_ptr()
    }
}
