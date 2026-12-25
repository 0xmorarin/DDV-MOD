//! 使用する Win32 API だけの最小定義。
#![allow(non_snake_case, clippy::upper_case_acronyms)]
use std::ffi::c_void;
pub type H = *mut c_void;

#[repr(C)] pub struct POINT { pub x: i32, pub y: i32 }
#[repr(C)] pub struct RECT { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }
#[repr(C)] pub struct MSG { pub hwnd: H, pub msg: u32, pub w: usize, pub l: isize, pub time: u32, pub pt: POINT }
#[repr(C)] pub struct WNDCLASSW {
    pub style: u32, pub proc_: unsafe extern "system" fn(H, u32, usize, isize) -> isize,
    pub cls: i32, pub wnd: i32, pub inst: H, pub icon: H, pub cursor: H, pub bg: H,
    pub menu: *const u16, pub name: *const u16,
}
#[repr(C)] pub struct PAINTSTRUCT { pub hdc: H, pub erase: i32, pub rc: RECT, pub a: i32, pub b: i32, pub res: [u8; 32] }
#[repr(C)] pub struct PROCESSENTRY32W {
    pub size: u32, pub usage: u32, pub pid: u32, pub heap: usize, pub module: u32, pub threads: u32,
    pub parent: u32, pub pri: i32, pub flags: u32, pub exe: [u16; 260],
}
#[repr(C)] pub struct MODULEENTRY32W {
    pub size: u32, pub id: u32, pub pid: u32, pub g: u32, pub p: u32, pub base: *mut u8,
    pub len: u32, pub h: H, pub name: [u16; 256], pub path: [u16; 260],
}
#[repr(C)] #[derive(Default)] pub struct XINPUT_STATE { pub packet: u32, pub buttons: u16, pub lt: u8, pub rt: u8, pub axes: [i16; 4] }

#[link(name = "kernel32")] extern "system" {
    pub fn OpenProcess(a: u32, i: i32, pid: u32) -> H;
    pub fn CloseHandle(h: H) -> i32;
    pub fn WaitForSingleObject(h: H, ms: u32) -> u32;
    pub fn ReadProcessMemory(h: H, a: *const c_void, b: *mut c_void, n: usize, r: *mut usize) -> i32;
    pub fn WriteProcessMemory(h: H, a: *mut c_void, b: *const c_void, n: usize, r: *mut usize) -> i32;
    pub fn VirtualAllocEx(h: H, a: *mut c_void, n: usize, t: u32, p: u32) -> H;
    pub fn VirtualProtectEx(h: H, a: *mut c_void, n: usize, p: u32, o: *mut u32) -> i32;
    pub fn FlushInstructionCache(h: H, a: *const c_void, n: usize) -> i32;
    pub fn CreateToolhelp32Snapshot(f: u32, pid: u32) -> H;
    pub fn Process32FirstW(h: H, e: *mut PROCESSENTRY32W) -> i32;
    pub fn Process32NextW(h: H, e: *mut PROCESSENTRY32W) -> i32;
    pub fn Module32FirstW(h: H, e: *mut MODULEENTRY32W) -> i32;
    pub fn Module32NextW(h: H, e: *mut MODULEENTRY32W) -> i32;
    pub fn CreateMutexW(a: *const c_void, o: i32, n: *const u16) -> H;
    pub fn GetLastError() -> u32;
    pub fn GetModuleHandleW(n: *const u16) -> H;
}
#[link(name = "user32")] extern "system" {
    pub fn RegisterClassW(c: *const WNDCLASSW) -> u16;
    pub fn CreateWindowExW(ex: u32, c: *const u16, t: *const u16, s: u32, x: i32, y: i32, w: i32, h: i32, p: H, m: H, i: H, l: *const c_void) -> H;
    pub fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
    pub fn PeekMessageW(m: *mut MSG, h: H, a: u32, b: u32, r: u32) -> i32;
    pub fn DispatchMessageW(m: *const MSG) -> isize;
    pub fn ShowWindow(h: H, c: i32) -> i32;
    pub fn SetWindowPos(h: H, a: H, x: i32, y: i32, w: i32, hh: i32, f: u32) -> i32;
    pub fn GetWindowRect(h: H, r: *mut RECT) -> i32;
    pub fn SetLayeredWindowAttributes(h: H, k: u32, a: u8, f: u32) -> i32;
    pub fn InvalidateRect(h: H, r: *const RECT, e: i32) -> i32;
    pub fn BeginPaint(h: H, p: *mut PAINTSTRUCT) -> H;
    pub fn EndPaint(h: H, p: *const PAINTSTRUCT) -> i32;
    pub fn FillRect(d: H, r: *const RECT, b: H) -> i32;
    pub fn RegisterHotKey(h: H, id: i32, m: u32, vk: u32) -> i32;
    pub fn UnregisterHotKey(h: H, id: i32) -> i32;
    pub fn GetForegroundWindow() -> H;
    pub fn GetWindowThreadProcessId(h: H, pid: *mut u32) -> u32;
    pub fn GetAsyncKeyState(vk: i32) -> i16;
    pub fn MessageBoxW(h: H, t: *const u16, c: *const u16, f: u32) -> i32;
    pub fn SetProcessDPIAware() -> i32;
}
#[link(name = "gdi32")] extern "system" {
    pub fn CreateSolidBrush(c: u32) -> H;
    pub fn DeleteObject(o: H) -> i32;
    pub fn SelectObject(d: H, o: H) -> H;
    pub fn SetTextColor(d: H, c: u32) -> u32;
    pub fn SetBkMode(d: H, m: i32) -> i32;
    pub fn TextOutW(d: H, x: i32, y: i32, s: *const u16, n: i32) -> i32;
    pub fn CreateFontW(h: i32, w: i32, e: i32, o: i32, wt: i32, i: u32, u: u32, s: u32, c: u32, op: u32, cp: u32, q: u32, p: u32, f: *const u16) -> H;
}
#[link(name = "shell32")] extern "system" {
    pub fn ShellExecuteW(h: H, op: *const u16, f: *const u16, p: *const u16, d: *const u16, s: i32) -> isize;
}
#[link(name = "xinput")] extern "system" {
    pub fn XInputGetState(i: u32, s: *mut XINPUT_STATE) -> u32;
}

pub fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn from_w(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())]) }
