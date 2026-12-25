#![windows_subsystem = "windows"]
mod cheats;
mod config;
mod game;
mod win;

use cheats::{Hold, CHEATS};
use game::{Game, State};
use std::{cell::RefCell, mem, ops::Range, ptr::{null, null_mut}, thread::sleep, time::{Duration, Instant}};
use win::*;

const TITLE: &str = "DDV-MOD";
const W: i32 = 620;
const ROW: i32 = 30;
const VIS: usize = 16; // 一度に表示する行数
const KEYS: [(i32, u32); 6] = [(2, 0x26), (3, 0x28), (4, 0x0D), (5, 0x1B), (6, 0x25), (7, 0x27)]; // ↑ ↓ Enter Esc ← →

struct Ui { sel: usize, on: Vec<bool>, st: Vec<State>, msg: &'static str }
thread_local!(static UI: RefCell<Ui> = const { RefCell::new(Ui { sel: 0, on: vec![], st: vec![], msg: "" }) });

/// メニューの行 = CHEATS の範囲。同じグループは1行にまとめる。
fn rows() -> Vec<Range<usize>> {
    let mut v: Vec<Range<usize>> = vec![];
    for (i, c) in CHEATS.iter().enumerate() {
        match v.last_mut() {
            Some(r) if !c.group.is_empty() && CHEATS[r.start].group == c.group => r.end = i + 1,
            _ => v.push(i..i + 1),
        }
    }
    v
}

fn height() -> i32 { 60 + ROW * VIS.min(rows().len()) as i32 + 66 }

unsafe fn text(d: H, x: i32, y: i32, c: u32, s: &str) {
    let v: Vec<u16> = s.encode_utf16().collect();
    SetTextColor(d, c);
    TextOutW(d, x, y, v.as_ptr(), v.len() as i32);
}
unsafe fn fill(d: H, r: RECT, c: u32) {
    let b = CreateSolidBrush(c);
    FillRect(d, &r, b);
    DeleteObject(b);
}
unsafe fn draw(d: H, u: &Ui) {
    fill(d, RECT { l: 0, t: 0, r: W, b: height() }, 0x2A1E1A);
    let f = CreateFontW(-18, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w("Yu Gothic UI").as_ptr());
    let old = SelectObject(d, f);
    SetBkMode(d, 1);
    text(d, 20, 16, 0xFFD9A0, TITLE);
    let rows = rows();
    let vis = VIS.min(rows.len());
    let top = u.sel.saturating_sub(vis / 2).min(rows.len() - vis);
    text(d, W - 90, 16, 0xA0A0A0, &format!("{} / {}", u.sel + 1, rows.len()));
    for (n, r) in rows.iter().enumerate().skip(top).take(vis) {
        let y = 56 + ROW * (n - top) as i32;
        if n == u.sel { fill(d, RECT { l: 10, t: y - 3, r: W - 10, b: y + ROW - 5 }, 0x5A4030); }
        let c = &CHEATS[r.start];
        text(d, 20, y, 0xF0F0F0, if c.group.is_empty() { c.label } else { c.group });
        let act = r.clone().find(|&i| u.on[i]);
        let (s, col) = match act {
            _ if r.clone().all(|i| u.st[i] == State::Unsupported) => ("未対応", 0x7070FF),
            Some(i) => (if c.group.is_empty() { "オン" } else { CHEATS[i].label }, 0x90F090),
            None => ("オフ", 0xA0A0A0),
        };
        // 長い値は左に広げる
        text(d, W - 110 - 17 * (s.chars().count() as i32 - 5).max(0), y, col, s);
    }
    let y = 62 + ROW * vis as i32;
    text(d, 20, y, 0x80C0FF, u.msg);
    text(d, 20, y + 28, 0xC0C0C0, "↑↓ 選択   ←→ / Enter 切り替え   Esc / Insert 閉じる");
    SelectObject(d, old);
    DeleteObject(f);
}

unsafe extern "system" fn wndproc(h: H, m: u32, wp: usize, lp: isize) -> isize {
    if m == 0x000F {
        let mut p: PAINTSTRUCT = mem::zeroed();
        let d = BeginPaint(h, &mut p);
        UI.with(|u| draw(d, &u.borrow()));
        EndPaint(h, &p);
        return 0;
    }
    DefWindowProcW(h, m, wp, lp)
}

fn alert(s: &str) { unsafe { MessageBoxW(null_mut(), w(s).as_ptr(), w(TITLE).as_ptr(), 0x40000); } }

fn attach() -> Option<Result<Game, ()>> {
    let pid = game::find_pid("ddv.exe")?;
    let base = game::module_base(pid, "GameAssembly.dll")?;
    Some(Game::open(pid, base).ok_or(()))
}

fn wait_game() -> Result<Game, &'static str> {
    if game::find_pid("ddv.exe").is_none() {
        let r = unsafe { ShellExecuteW(null_mut(), w("open").as_ptr(), w("steam://rungameid/1401590").as_ptr(), null(), null(), 1) };
        if r <= 32 { return Err("Steamを起動できませんでした。インストールされているか確認してください。"); }
    }
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(300) {
        match attach() {
            Some(Ok(g)) => return Ok(g),
            Some(Err(())) => return Err("ゲームのプロセスを開けませんでした。"),
            None => sleep(Duration::from_millis(500)),
        }
    }
    Err("5分待ちましたが、ゲームが起動しませんでした。")
}

fn pressed() -> [bool; 2] {
    unsafe {
        let mut s = XINPUT_STATE::default();
        let pad = XInputGetState(0, &mut s) == 0;
        [GetAsyncKeyState(0x56) < 0 || pad && s.lt > 100, GetAsyncKeyState(0x42) < 0 || pad && s.buttons & 0x200 != 0]
    }
}
fn is_held(h: Hold, p: [bool; 2]) -> bool {
    match h { Hold::No => true, Hold::LtV => p[0], Hold::RbB => p[1] }
}

/// 行の選択を1つ進める (back なら戻す)。グループは「オフ → 各項目 → オフ」と回る。
fn change(g: &Game, u: &mut Ui, back: bool) -> bool {
    let r = rows()[u.sel].clone();
    let list: Vec<usize> = r.clone().filter(|&i| u.st[i] != State::Unsupported).collect();
    if list.is_empty() { return false; }
    let cur = list.iter().position(|&i| u.on[i]);
    let n = list.len() + 1;
    let next = (cur.map_or(0, |p| p + 1) + if back { list.len() } else { 1 }) % n;
    if let Some(p) = cur {
        if !g.set(&CHEATS[list[p]], false) { return false; }
        u.on[list[p]] = false;
    }
    if next > 0 {
        let i = list[next - 1];
        // 長押し型は設定だけ切り替え、run のループが書き込む
        if CHEATS[i].hold == Hold::No && !g.set(&CHEATS[i], true) { return false; }
        u.on[i] = true;
    }
    true
}

fn run(g: Game) {
    let path = config::path();
    let mut on = config::load(&path);
    // 前回の MOD が残した書き換えを戻してから、対応状況を調べる
    for c in CHEATS { if g.state(c) == State::On { g.set(c, false); } }
    let st: Vec<State> = CHEATS.iter().map(|c| g.state(c)).collect();
    for r in rows() {
        // グループで有効にするのは1つだけ
        if let Some(k) = r.clone().find(|&i| on[i]) { for i in r { on[i] = i == k; } }
    }
    // 保存値を反映する。長押し型は押すまで書き込まない。
    for (i, c) in CHEATS.iter().enumerate() {
        if st[i] != State::Unsupported && on[i] && c.hold == Hold::No { g.set(c, true); }
    }
    let bad = st.contains(&State::Unsupported);
    UI.with(|u| *u.borrow_mut() = Ui { sel: 0, on, st, msg: if bad { "ゲームのバージョンが未対応の項目があります (対応: 1.26.10)" } else { "" } });

    unsafe {
        let (cls, inst) = (w("DdvModMenu"), GetModuleHandleW(null()));
        let wc = WNDCLASSW { style: 0, proc_: wndproc, cls: 0, wnd: 0, inst, icon: null_mut(), cursor: null_mut(), bg: null_mut(), menu: null(), name: cls.as_ptr() };
        RegisterClassW(&wc);
        // LAYERED|TOPMOST|TRANSPARENT|TOOLWINDOW|NOACTIVATE: ゲームのフォーカスを奪わない
        let hwnd = CreateWindowExW(0x0800_00A8 | 0x0008_0000, cls.as_ptr(), w(TITLE).as_ptr(), 0x8000_0000, 0, 0, W, height(), null_mut(), null_mut(), inst, null());
        SetLayeredWindowAttributes(hwnd, 0, 235, 2);

        let (mut open, mut focused, mut keys, mut held) = (false, false, false, [false; 2]);
        let nrows = rows().len();
        while !g.exited() {
            let mut m: MSG = mem::zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, 1) != 0 {
                if m.msg != 0x0312 { DispatchMessageW(&m); continue; }
                UI.with(|u| {
                    let u = &mut *u.borrow_mut();
                    match m.w {
                        1 => open = !open,
                        2 => u.sel = (u.sel + nrows - 1) % nrows,
                        3 => u.sel = (u.sel + 1) % nrows,
                        4 | 6 | 7 => {
                            u.msg = if !change(&g, u, m.w == 6) { "切り替えられませんでした" }
                                else if config::save(&path, &u.on).is_err() { "設定を保存できませんでした" }
                                else if rows()[u.sel].clone().any(|i| u.on[i] && CHEATS[i].group == cheats::GET_ALL) { "ワードローブを開くと入手します (元に戻せません)" }
                                else { "" };
                        }
                        5 => open = false,
                        _ => {}
                    }
                });
                InvalidateRect(hwnd, null(), 0);
            }

            let (fg, mut pid) = (GetForegroundWindow(), 0);
            GetWindowThreadProcessId(fg, &mut pid);
            let f = pid == g.pid;
            if f != focused {
                focused = f;
                if f { RegisterHotKey(null_mut(), 1, 0x4000, 0x2D); } else { UnregisterHotKey(null_mut(), 1); }
            }
            let show = open && focused;
            if show != keys {
                keys = show;
                for (id, vk) in KEYS {
                    if show { RegisterHotKey(null_mut(), id, 0, vk); } else { UnregisterHotKey(null_mut(), id); }
                }
                if show {
                    let mut r: RECT = mem::zeroed();
                    GetWindowRect(fg, &mut r);
                    SetWindowPos(hwnd, -1isize as H, r.l + 40, r.t + 60, W, height(), 0x10);
                }
                ShowWindow(hwnd, if show { 4 } else { 0 });
            }

            let press = if focused { pressed() } else { [false; 2] };
            if press != held {
                held = press;
                UI.with(|u| {
                    let u = u.borrow();
                    for (i, c) in CHEATS.iter().enumerate() {
                        if c.hold != Hold::No && u.st[i] != State::Unsupported { g.set(c, is_held(c.hold, press) && u.on[i]); }
                    }
                });
            }
            sleep(Duration::from_millis(10));
        }
    }
}

fn main() {
    unsafe {
        SetProcessDPIAware();
        CreateMutexW(null(), 0, w("DDV-MOD-single").as_ptr());
        if GetLastError() == 183 { return alert("すでに起動しています。ゲーム中に Insert キーを押してください。"); }
    }
    match wait_game() {
        Ok(g) => run(g),
        Err(e) => alert(e),
    }
}

/// メニューを画像に描いて確認する (DDV_BMP に出力先を指定)。
#[test]
fn render_menu() {
    #[link(name = "gdi32")] extern "system" {
        fn CreateCompatibleDC(d: H) -> H;
        fn CreateDIBSection(d: H, i: *const u8, u: u32, b: *mut *mut u8, s: H, o: u32) -> H;
        fn GdiFlush() -> i32;
    }
    let (ww, hh) = (W, height());
    let mut hdr = Vec::new();
    for v in [40u32, ww as u32, -hh as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { hdr.extend(v.to_le_bytes()); }
    unsafe {
        let d = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let b = CreateDIBSection(d, hdr.as_ptr(), 0, &mut bits, null_mut(), 0);
        assert!(!b.is_null());
        SelectObject(d, b);
        draw(d, &Ui {
            sel: std::env::var("DDV_SEL").ok().and_then(|s| s.parse().ok()).unwrap_or(1),
            on: (0..CHEATS.len()).map(|i| i % 6 == 0).collect(),
            st: (0..CHEATS.len()).map(|i| if i == 4 { State::Unsupported } else { State::Off }).collect(),
            msg: "メッセージの表示例" });
        GdiFlush();
        let n = (ww * hh * 4) as usize;
        let px = std::slice::from_raw_parts(bits, n);
        assert!(px.chunks(4).any(|p| p[0] > 200));
        if let Ok(p) = std::env::var("DDV_BMP") {
            let mut o = b"BM".to_vec();
            for v in [54 + n as u32, 0, 54] { o.extend(v.to_le_bytes()); }
            o.extend(&hdr); o.extend(px);
            std::fs::write(p, o).unwrap();
        }
    }
}
