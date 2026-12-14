//! Check only the server of the open, outbound pipe. Never trust a name supplied by a peer.
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::Read,
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
};
use windows_sys::Win32::{
    Foundation::WAIT_TIMEOUT,
    Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
    System::{
        Pipes::GetNamedPipeServerProcessId,
        Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            QueryFullProcessImageNameW, WaitForSingleObject,
        },
    },
};

const PIN: Option<&str> = option_env!("SHANHAI_ADVISOR_SHA256");

#[derive(Default)]
pub(super) struct Verifier {
    // Every snapshot has its own connection. Keep the verified process and file open
    // so a new process cannot inherit approval just by reusing a PID or path.
    verified: Option<Peer>,
}

struct Peer {
    id: u32,
    process: OwnedHandle,
    _image: File,
}

impl Peer {
    fn alive(&self) -> bool {
        // SAFETY: the owned handle has SYNCHRONIZE access and outlives the call.
        unsafe { WaitForSingleObject(self.process.as_raw_handle(), 0) == WAIT_TIMEOUT }
    }
}

impl Verifier {
    pub(super) fn expire(&mut self) {
        if self.verified.as_ref().is_some_and(|p| !p.alive()) {
            self.verified = None;
        }
    }

    pub(super) fn accepts(&mut self, pipe: &File) -> bool {
        let mut id = 0;
        // SAFETY: both the pipe and the output slot remain valid through the call.
        if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut id) } == 0 || id == 0 {
            return false;
        }
        if !self.verified.as_ref().is_some_and(|p| p.id == id) {
            self.verified = verify(id);
        }
        self.verified.as_ref().is_some_and(Peer::alive)
    }
}

fn verify(id: u32) -> Option<Peer> {
    // SAFETY: non-inheritable query/synchronize handle, owned exactly once on success.
    let raw = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            id,
        )
    };
    if raw.is_null() {
        return None;
    }
    let process = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut path = vec![0u16; 32768];
    let mut len = path.len() as u32;
    // SAFETY: len is the number of writable UTF-16 units in path.
    if unsafe { QueryFullProcessImageNameW(raw, 0, path.as_mut_ptr(), &mut len) } == 0 {
        return None;
    }
    let path = PathBuf::from(OsString::from_wide(&path[..len as usize]));
    let image = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .ok()?;
    match PIN {
        Some(pin) if matches_pin(&image, pin) => (),
        // Local editor builds may run the project's own unpacked .NET debug apphost.
        #[cfg(debug_assertions)]
        None if path
            == PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .parent()?
                .join("tools/Shanhai.Advisor/bin/Debug/net10.0-windows/Shanhai.Advisor.exe") => {}
        _ => return None,
    }
    Some(Peer {
        id,
        process,
        _image: image,
    })
}

fn matches_pin(image: &File, pin: &str) -> bool {
    const MAX_SIZE: u64 = 128 * 1024 * 1024;
    if pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let mut expected = [0; 32];
    for (i, byte) in expected.iter_mut().enumerate() {
        let Ok(value) = u8::from_str_radix(&pin[2 * i..2 * i + 2], 16) else {
            return false;
        };
        *byte = value;
    }
    let Ok(meta) = image.metadata() else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_SIZE {
        return false;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    if image.take(MAX_SIZE + 1).read_to_end(&mut bytes).is_err() || bytes.len() as u64 != meta.len()
    {
        return false;
    }
    let mut actual = [0; 32];
    // SAFETY: bounded input and a SHA-256 sized output; no secret is used.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            std::ptr::null(),
            0,
            bytes.as_ptr(),
            bytes.len() as u32,
            actual.as_mut_ptr(),
            32,
        )
    };
    status == 0 && actual == expected
}
