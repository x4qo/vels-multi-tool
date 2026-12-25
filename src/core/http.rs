use super::util::{pcw, wide};
use std::ffi::c_void;
use std::io::Write;
use std::sync::OnceLock;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{PCWSTR, w};

#[derive(Default, Debug)]
pub struct Response {
    pub status: u32,
    pub body: Vec<u8>,
    pub ok: bool,
    pub csrf: String,
    pub ticket: String,
}

impl Response {
    pub fn good(&self) -> bool {
        self.ok && self.status == 200
    }
    pub fn json(&self) -> Option<serde_json::Value> {
        if self.good() { serde_json::from_slice(&self.body).ok() } else { None }
    }
    pub fn moderated(&self) -> bool {
        self.body.windows(9).any(|w| w == b"moderated")
    }
}

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

struct Session(*mut c_void);
unsafe impl Send for Session {}
unsafe impl Sync for Session {}

fn session() -> *mut c_void {
    static S: OnceLock<Session> = OnceLock::new();
    S.get_or_init(|| unsafe {
        let h = WinHttpOpen(w!("VelsMultiTool/1.0"), WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if !h.is_null() {
            let _ = WinHttpSetTimeouts(h, 30000, 30000, 60000, 60000);
            let idle: u32 = 15000;
            let _ = WinHttpSetOption(Some(h), WINHTTP_OPTION_MAX_CONNS_PER_SERVER, Some(&6u32.to_le_bytes()));
            let _ = idle;
        }
        Session(h)
    })
    .0
}

fn header(req: *mut c_void, name: &str) -> String {
    let n = wide(name);
    let mut size = 0u32;
    unsafe {
        let _ = WinHttpQueryHeaders(req, WINHTTP_QUERY_CUSTOM, pcw(&n), None, &mut size, std::ptr::null_mut());
        if size == 0 {
            return String::new();
        }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        if WinHttpQueryHeaders(req, WINHTTP_QUERY_CUSTOM, pcw(&n), Some(buf.as_mut_ptr() as *mut c_void), &mut size, std::ptr::null_mut()).is_err() {
            return String::new();
        }
        super::util::from_wide(&buf)
    }
}

fn number(req: *mut c_void, what: u32) -> Option<u32> {
    let mut v = 0u32;
    let mut size = 4u32;
    unsafe {
        WinHttpQueryHeaders(req, what | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut v as *mut u32 as *mut c_void), &mut size, std::ptr::null_mut())
            .ok()
            .map(|_| v)
    }
}

fn open(method: &str, host: &str, path: &str, cookie: &str, headers: &[(&str, &str)], body: &[u8]) -> Option<(Handle, Handle)> {
    unsafe {
        let host_w = wide(host);
        let conn = Handle(WinHttpConnect(session(), pcw(&host_w), INTERNET_DEFAULT_HTTPS_PORT, 0));
        if conn.0.is_null() {
            return None;
        }
        let (m, p) = (wide(method), wide(path));
        let req = Handle(WinHttpOpenRequest(conn.0, pcw(&m), pcw(&p), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
        if req.0.is_null() {
            return None;
        }
        WinHttpSetOption(Some(req.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&WINHTTP_DISABLE_COOKIES.to_le_bytes())).ok()?;
        let mut block = String::new();
        if !cookie.is_empty() {
            block.push_str(&format!("Cookie: .ROBLOSECURITY={cookie}\r\n"));
        }
        for (k, v) in headers {
            block.push_str(&format!("{k}: {v}\r\n"));
        }
        if !block.is_empty() {
            let w: Vec<u16> = block.encode_utf16().collect();
            let _ = WinHttpAddRequestHeaders(req.0, &w, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE);
        }
        let ptr = if body.is_empty() { None } else { Some(body.as_ptr() as *const c_void) };
        WinHttpSendRequest(req.0, None, ptr, body.len() as u32, body.len() as u32, 0).ok()?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).ok()?;
        Some((conn, req))
    }
}

fn drain(req: *mut c_void, mut sink: impl FnMut(&[u8]) -> bool) -> bool {
    let mut buf = vec![0u8; 32 * 1024];
    loop {
        let mut read = 0u32;
        if unsafe { WinHttpReadData(req, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read) }.is_err() {
            return false;
        }
        if read == 0 {
            return true;
        }
        if !sink(&buf[..read as usize]) {
            return false;
        }
    }
}

pub fn request(method: &str, host: &str, path: &str, cookie: &str, headers: &[(&str, &str)], body: &str) -> Response {
    let mut r = Response::default();
    let Some((_conn, req)) = open(method, host, path, cookie, headers, body.as_bytes()) else { return r };
    r.status = number(req.0, WINHTTP_QUERY_STATUS_CODE).unwrap_or(0);
    r.ok = true;
    r.csrf = header(req.0, "x-csrf-token");
    r.ticket = header(req.0, "rbx-authentication-ticket");
    drain(req.0, |b| {
        r.body.extend_from_slice(b);
        true
    });
    r
}

pub fn get(host: &str, path: &str) -> Response {
    request("GET", host, path, "", &[], "")
}

pub fn get_as(host: &str, path: &str, cookie: &str) -> Response {
    request("GET", host, path, cookie, &[], "")
}

pub fn post_json(host: &str, path: &str, cookie: &str, headers: &[(&str, &str)], body: &str) -> Response {
    let mut h: Vec<(&str, &str)> = headers.to_vec();
    h.push(("Content-Type", "application/json"));
    let first = request("POST", host, path, cookie, &h, body);
    if first.status == 403 && !first.csrf.is_empty() {
        h.push(("X-CSRF-TOKEN", &first.csrf));
        return request("POST", host, path, cookie, &h, body);
    }
    first
}

pub fn split_url(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    Some(match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    })
}

pub fn download(url: &str) -> Vec<u8> {
    let Some((host, path)) = split_url(url) else { return Vec::new() };
    let r = get(host, path);
    if r.good() { r.body } else { Vec::new() }
}

pub fn download_file(url: &str, dest: &std::path::Path, mut progress: impl FnMut(f32)) -> bool {
    let ok = (|| {
        let (host, path) = split_url(url)?;
        let (_conn, req) = open("GET", host, path, "", &[], b"")?;
        if number(req.0, WINHTTP_QUERY_STATUS_CODE)? != 200 {
            return None;
        }
        let total = number(req.0, WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as u64;
        let mut out = std::fs::File::create(dest).ok()?;
        let mut got = 0u64;
        let done = drain(req.0, |b| {
            got += b.len() as u64;
            if total > 0 {
                progress(got as f32 / total as f32);
            }
            out.write_all(b).is_ok()
        });
        if done && total > 0 && got < total {
            super::util::log(format!("[!] {} stopped short ({got} of {total} bytes).", super::util::file_name(dest)));
            return None;
        }
        done.then_some(())
    })()
    .is_some();
    if !ok {
        let _ = std::fs::remove_file(dest);
    }
    ok
}

pub mod local {
    use super::*;

    pub fn get(port: u16, path: &str) -> String {
        unsafe {
            let s = Handle(WinHttpOpen(w!("VelsMultiTool/1.0"), WINHTTP_ACCESS_TYPE_NO_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
            let c = Handle(WinHttpConnect(s.0, w!("127.0.0.1"), port, 0));
            let p = wide(path);
            let r = Handle(WinHttpOpenRequest(c.0, w!("GET"), pcw(&p), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_OPEN_REQUEST_FLAGS(0)));
            let mut out = Vec::new();
            if !r.0.is_null() && WinHttpSendRequest(r.0, None, None, 0, 0, 0).is_ok() && WinHttpReceiveResponse(r.0, std::ptr::null_mut()).is_ok() {
                drain(r.0, |b| {
                    out.extend_from_slice(b);
                    true
                });
            }
            String::from_utf8_lossy(&out).into_owned()
        }
    }

    pub struct Socket {
        ws: Handle,
        _c: Handle,
        _s: Handle,
    }

    impl Socket {
        pub fn open(port: u16, path: &str) -> Option<Socket> {
            unsafe {
                let s = Handle(WinHttpOpen(w!("VelsMultiTool/1.0"), WINHTTP_ACCESS_TYPE_NO_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
                let c = Handle(WinHttpConnect(s.0, w!("127.0.0.1"), port, 0));
                let p = wide(path);
                let r = Handle(WinHttpOpenRequest(c.0, w!("GET"), pcw(&p), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_OPEN_REQUEST_FLAGS(0)));
                if r.0.is_null() {
                    return None;
                }
                WinHttpSetOption(Some(r.0), WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, None).ok()?;
                WinHttpSendRequest(r.0, None, None, 0, 0, 0).ok()?;
                WinHttpReceiveResponse(r.0, std::ptr::null_mut()).ok()?;
                let ws = Handle(WinHttpWebSocketCompleteUpgrade(r.0, None));
                (!ws.0.is_null()).then_some(Socket { ws, _c: c, _s: s })
            }
        }

        pub fn send(&self, text: &str) -> bool {
            unsafe { WinHttpWebSocketSend(self.ws.0, WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE, Some(text.as_bytes())) == 0 }
        }

        pub fn receive(&self) -> Option<String> {
            let mut out = Vec::new();
            let mut buf = vec![0u8; 8192];
            loop {
                let mut read = 0u32;
                let mut kind = WINHTTP_WEB_SOCKET_BUFFER_TYPE::default();
                let e = unsafe { WinHttpWebSocketReceive(self.ws.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read, &mut kind) };
                if e != 0 {
                    return None;
                }
                out.extend_from_slice(&buf[..read as usize]);
                if kind == WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE || kind == WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE {
                    return Some(String::from_utf8_lossy(&out).into_owned());
                }
            }
        }
    }
}
