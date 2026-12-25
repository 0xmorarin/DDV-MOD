//! ゲームのプロセスを探してメモリを読み書きする。
use crate::{cheats::{Cheat, New, Op, Patch}, win::*};
use std::{cell::RefCell, collections::HashMap, mem};

const ACCESS: u32 = 0x0008 | 0x0010 | 0x0020 | 0x0400 | 0x0010_0000; // VM_OPERATION|READ|WRITE|QUERY|SYNCHRONIZE

/// 確保した領域と、(RVA, コード) ごとの割り当て先
#[derive(Default)]
struct Caves { page: usize, used: usize, at: HashMap<(usize, usize), usize> }
const PAGE: usize = 0x4000;

pub struct Game { pub h: H, pub pid: u32, pub base: usize, caves: RefCell<Caves> }

fn rel32(from: usize, to: usize) -> [u8; 4] { (to.wrapping_sub(from + 4) as i32).to_le_bytes() }

fn assemble(ops: &[Op], base: usize, at: usize) -> Vec<u8> {
    let mut v = Vec::new();
    for o in ops {
        match o {
            Op::B(b) => v.extend_from_slice(b),
            Op::Abs(r) => v.extend((base + r).to_le_bytes()),
            Op::Jmp(r) | Op::Call(r) => { v.push(if matches!(o, Op::Jmp(_)) { 0xE9 } else { 0xE8 }); let f = at + v.len(); v.extend(rel32(f, base + r)); }
        }
    }
    v
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { Off, On, Unsupported }

impl Drop for Game { fn drop(&mut self) { unsafe { CloseHandle(self.h); } } }

pub fn find_pid(exe: &str) -> Option<u32> {
    unsafe {
        let s = CreateToolhelp32Snapshot(2, 0);
        if s as isize == -1 { return None; }
        let mut e: PROCESSENTRY32W = mem::zeroed();
        e.size = mem::size_of::<PROCESSENTRY32W>() as u32;
        let (mut ok, mut r) = (Process32FirstW(s, &mut e), None);
        while ok != 0 {
            if from_w(&e.exe).eq_ignore_ascii_case(exe) { r = Some(e.pid); break; }
            ok = Process32NextW(s, &mut e);
        }
        CloseHandle(s);
        r
    }
}

pub fn module_base(pid: u32, name: &str) -> Option<usize> {
    unsafe {
        let s = CreateToolhelp32Snapshot(0x8 | 0x10, pid);
        if s as isize == -1 { return None; }
        let mut e: MODULEENTRY32W = mem::zeroed();
        e.size = mem::size_of::<MODULEENTRY32W>() as u32;
        let (mut ok, mut r) = (Module32FirstW(s, &mut e), None);
        while ok != 0 {
            if from_w(&e.name).eq_ignore_ascii_case(name) { r = Some(e.base as usize); break; }
            ok = Module32NextW(s, &mut e);
        }
        CloseHandle(s);
        r
    }
}

impl Game {
    pub fn open(pid: u32, base: usize) -> Option<Game> {
        let h = unsafe { OpenProcess(ACCESS, 0, pid) };
        (!h.is_null()).then_some(Game { h, pid, base, caves: Default::default() })
    }
    pub fn exited(&self) -> bool { unsafe { WaitForSingleObject(self.h, 0) == 0 } }

    fn read(&self, rva: usize, n: usize) -> Option<Vec<u8>> {
        let (mut b, mut got) = (vec![0u8; n], 0);
        let ok = unsafe { ReadProcessMemory(self.h, self.base.wrapping_add(rva) as _, b.as_mut_ptr() as _, n, &mut got) };
        (ok != 0 && got == n).then_some(b)
    }
    fn write(&self, rva: usize, b: &[u8]) -> bool {
        let a = self.base.wrapping_add(rva) as *mut _;
        unsafe {
            let (mut old, mut tmp, mut n) = (0, 0, 0);
            if VirtualProtectEx(self.h, a, b.len(), 0x40, &mut old) == 0 { return false; }
            let ok = WriteProcessMemory(self.h, a, b.as_ptr() as _, b.len(), &mut n) != 0 && n == b.len();
            VirtualProtectEx(self.h, a, b.len(), old, &mut tmp);
            FlushInstructionCache(self.h, a, b.len());
            ok
        }
    }
    /// site から rel32 で届く範囲に実行可能ページを確保する。
    fn alloc_near(&self, site: usize) -> Option<usize> {
        const STEP: usize = 0x1_0000;
        let c = site & !(STEP - 1);
        (1..0x7000).flat_map(|i| [c.checked_sub(i * STEP), c.checked_add(i * STEP)]).flatten().find_map(|a| {
            let r = unsafe { VirtualAllocEx(self.h, a as _, PAGE, 0x3000, 0x40) } as usize;
            (r != 0).then_some(r)
        })
    }
    fn cave(&self, p: &Patch, ops: &[Op]) -> Option<usize> {
        let mut c = self.caves.borrow_mut();
        let key = (p.rva, ops.as_ptr() as usize);
        if let Some(&a) = c.at.get(&key) { return Some(a); }
        if c.page == 0 { c.page = self.alloc_near(self.base + p.rva)?; }
        let at = c.page + c.used;
        let code = assemble(ops, self.base, at);
        if c.used + code.len() > PAGE || !self.write(at.wrapping_sub(self.base), &code) { return None; }
        c.used = (c.used + code.len() + 15) & !15;
        c.at.insert(key, at);
        Some(at)
    }
    fn is_on(&self, p: &Patch, b: &[u8]) -> bool {
        match &p.new {
            New::Bytes(n) => b == *n,
            // 前回の MOD が残した jmp も、飛び先の中身が同じなら有効とみなす
            New::Cave(ops) => {
                if b[0] != 0xE9 || b[5..].iter().any(|&x| x != 0x90) { return false; }
                let rel = i32::from_le_bytes(b[1..5].try_into().unwrap()) as isize as usize;
                let at = (self.base + p.rva + 5).wrapping_add(rel);
                let code = assemble(ops, self.base, at);
                self.read(at.wrapping_sub(self.base), code.len()) == Some(code)
            }
        }
    }
    pub fn state(&self, c: &Cheat) -> State {
        let mut on = 0;
        for p in c.patches {
            match self.read(p.rva, p.old.len()) {
                // 値が元と同じ書き換えもあるので、オンの判定を先に行う
                Some(b) if self.is_on(p, &b) => on += 1,
                Some(b) if b == p.old => {}
                _ => return State::Unsupported,
            }
        }
        if on == c.patches.len() { State::On } else { State::Off }
    }
    fn enable(&self, p: &Patch) -> bool {
        match &p.new {
            New::Bytes(n) => self.write(p.rva, n),
            New::Cave(ops) => {
                let Some(at) = self.cave(p, ops) else { return false };
                let mut b = vec![0x90; p.old.len()];
                b[0] = 0xE9;
                b[1..5].copy_from_slice(&rel32(self.base + p.rva + 1, at));
                self.write(p.rva, &b)
            }
        }
    }
    /// 全箇所が既知の状態のときだけ書き込む。途中で失敗したら元に戻す。
    pub fn set(&self, c: &Cheat, on: bool) -> bool {
        if self.state(c) == State::Unsupported { return false; }
        for p in c.patches {
            if !(if on { self.enable(p) } else { self.write(p.rva, p.old) }) {
                if on { for q in c.patches { self.write(q.rva, q.old); } }
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cheats::CHEATS;

    #[test]
    fn toggles_and_rejects_unknown_bytes() {
        for c in CHEATS {
            let lo = c.patches.iter().map(|p| p.rva).min().unwrap();
            let hi = c.patches.iter().map(|p| p.rva + p.old.len()).max().unwrap();
            let mut buf = vec![0xAAu8; hi - lo];
            for p in c.patches { buf[p.rva - lo..][..p.old.len()].copy_from_slice(p.old); }
            let orig = buf.clone();
            let g = Game::open(std::process::id(), (buf.as_mut_ptr() as usize).wrapping_sub(lo)).unwrap();
            assert_eq!(g.state(c), State::Off);
            assert!(g.set(c, true));
            assert_eq!(g.state(c), State::On);
            for p in c.patches {
                let same = matches!(&p.new, New::Bytes(n) if *n == p.old);
                assert_eq!(&buf[p.rva - lo..][..p.old.len()] == p.old, same);
            }
            assert_ne!(buf, orig);
            // 別の MOD プロセスとして接続し直しても「オン」と判定できる
            let g = Game::open(std::process::id(), (buf.as_mut_ptr() as usize).wrapping_sub(lo)).unwrap();
            assert_eq!(g.state(c), State::On);
            assert!(g.set(c, false));
            assert_eq!(buf, orig);
            buf[c.patches[0].rva - lo] = 0x77;
            let broken = buf.clone();
            assert_eq!(g.state(c), State::Unsupported);
            assert!(!g.set(c, true));
            assert_eq!(buf, broken);
        }
    }

    /// インストール済みの GameAssembly.dll と元の命令が一致するか。
    #[test]
    fn matches_installed_game() {
        use std::io::{Read, Seek, SeekFrom};
        let path = std::env::var("DDV_DLL").unwrap_or(r"C:\Program Files (x86)\Steam\steamapps\common\Disney Dreamlight Valley\GameAssembly.dll".into());
        let mut f = std::fs::File::open(path).unwrap();
        let mut hd = vec![0; 4096];
        f.read_exact(&mut hd).unwrap();
        let u32_ = |o: usize| u32::from_le_bytes(hd[o..o + 4].try_into().unwrap()) as usize;
        let u16_ = |o: usize| u16::from_le_bytes(hd[o..o + 2].try_into().unwrap()) as usize;
        let pe = u32_(0x3c);
        let sec = pe + 24 + u16_(pe + 20);
        for p in CHEATS.iter().flat_map(|c| c.patches) {
            match &p.new { New::Bytes(n) => assert_eq!(p.old.len(), n.len()), New::Cave(_) => assert!(p.old.len() >= 5) }
            let s = (0..u16_(pe + 6)).map(|i| sec + 40 * i).find(|&s| (u32_(s + 12)..u32_(s + 12) + u32_(s + 16)).contains(&p.rva)).unwrap();
            f.seek(SeekFrom::Start((p.rva - u32_(s + 12) + u32_(s + 20)) as u64)).unwrap();
            let mut b = vec![0; p.old.len()];
            f.read_exact(&mut b).unwrap();
            assert_eq!(b, p.old, "rva {:#x}", p.rva);
        }
    }

    #[test]
    fn finds_self() {
        let exe = std::env::current_exe().unwrap();
        assert!(find_pid(exe.file_name().unwrap().to_str().unwrap()).is_some());
        assert!(module_base(std::process::id(), "kernel32.dll").is_some());
        assert!(find_pid("no-such-process.exe").is_none());
    }

    /// 書き換え後の通貨コードを実際に実行し、オンライン専用の通貨に影響しないことを確かめる。
    #[test]
    fn online_currencies_are_untouched() {
        use crate::cheats::{CURRENCY_TYPEINFO, SET_CURRENCIES_RET};
        const LO: usize = 0x4c00000;
        let size = CURRENCY_TYPEINFO + 0x1000 - LO;
        unsafe {
            let mem_ = VirtualAllocEx(-1isize as H, std::ptr::null_mut(), size, 0x3000, 0x40) as usize;
            assert_ne!(mem_, 0);
            let base = mem_.wrapping_sub(LO);
            let put = |rva: usize, b: &[u8]| std::ptr::copy_nonoverlapping(b.as_ptr(), base.wrapping_add(rva) as *mut u8, b.len());
            let g = Game::open(std::process::id(), base).unwrap();
            let cheat = |id: &str| CHEATS.iter().find(|c| c.id == id).unwrap();
            let (spend, add) = (cheat("currency_no_decrease"), cheat("currency_max"));

            // 本来の SpendCurrency の代わり: 0x77 を返す
            put(0x4ce31b0, spend.patches[0].old);
            put(0x4ce31b5, &[0xB8, 0x77, 0, 0, 0, 0xC3]);
            // AddCurrency の該当部分: (通貨, 加算量, 残高) → 新しい残高
            let pre = [0x53u8, 0x57, 0x89, 0xCB, 0x89, 0xD7, 0x44, 0x89, 0xC0, 0x4C, 0x63, 0xC7, 0x4C, 0x63, 0xC8, 0x4D, 0x01, 0xC8, 0x49, 0x81, 0xF8, 0xFF, 0xFF, 0xFF, 0x7F];
            let entry = 0x4ce2c25 - pre.len();
            put(entry, &pre);
            put(0x4ce2c25, add.patches[0].old);
            put(0x4ce2c2c, &[0x44, 0x8B, 0xC7, 0x2B, 0xF8]);
            put(0x4ce2c31, &[0x44, 0x89, 0xC0, 0x5F, 0x5B, 0xC3]);

            let ids: Vec<i32> = (0..12).map(|i| 1000 + i).collect(); // [1]=スターコイン [2]=ムーンストーン [5]=PixelDust
            let mut class = vec![0u8; 0x100];
            class[0xB8..0xC0].copy_from_slice(&(ids.as_ptr() as usize).to_le_bytes());
            let slot = base.wrapping_add(CURRENCY_TYPEINFO) as *mut usize;
            let sp: extern "system" fn(usize, i32, i32, usize) -> i32 = mem::transmute(base.wrapping_add(0x4ce31b0));
            // 第5引数の位置が、本物の AddCurrency での戻り先 [rsp+38h] に当たる
            let ad5: extern "system" fn(i32, i32, i32, usize, usize) -> i32 = mem::transmute(base.wrapping_add(entry));
            let ad = |id, n, have| ad5(id, n, have, 0, 0);
            const MAX: i32 = i32::MAX;

            assert_eq!((sp(0, 1001, 5, 0), ad(1001, 5, 10)), (0x77, 15));
            assert!(g.set(spend, true) && g.set(add, true));

            // 型情報が未初期化の間は本来の処理
            for v in [0usize, 0x6000_0001, class.as_ptr() as usize] {
                slot.write_volatile(v);
                assert_eq!((sp(0, 1001, 5, 0), ad(1001, 5, 10)), (0x77, 15));
            }
            class[0xE4] = 1;
            slot.write_volatile(class.as_ptr() as usize);
            for (i, &id) in ids.iter().enumerate() {
                let native = matches!(i, 0 | 2 | 5);
                assert_eq!(sp(0, id, 5, 0), if native { 0x77 } else { 0 }, "spend {i}");
                assert_eq!(ad(id, 5, 10), if native { 15 } else { MAX }, "add {i}");
            }
            // 残高の同期では最大にしない
            for &id in &ids { assert_eq!(ad5(id, 5, 10, 0, base.wrapping_add(SET_CURRENCIES_RET)), 15); }
            // ストア別など未知の通貨、本来の上限処理
            assert_eq!((sp(0, 9999, 5, 0), ad(9999, 5, 10)), (0x77, 15));
            assert_eq!(ad(1002, 5, MAX - 1), MAX);

            assert!(g.set(spend, false) && g.set(add, false));
            assert_eq!((sp(0, 1001, 5, 0), ad(1001, 5, 10)), (0x77, 15));
        }
    }

    fn sandbox(lo: usize, hi: usize) -> usize {
        let m = unsafe { VirtualAllocEx(-1isize as H, std::ptr::null_mut(), hi - lo, 0x3000, 0x40) } as usize;
        assert_ne!(m, 0);
        m.wrapping_sub(lo)
    }
    unsafe fn put(base: usize, rva: usize, b: &[u8]) { std::ptr::copy_nonoverlapping(b.as_ptr(), base.wrapping_add(rva) as *mut u8, b.len()); }

    /// 天候のコードを実行し、違う天候のときだけ正しい名前で上書きを呼ぶことを確かめる。
    #[test]
    fn weather_sets_only_when_different() {
        use crate::cheats::{IL2CPP_STRING_NEW, SET_WEATHER};
        let base = sandbox(0x641000, 0x51ef000);
        let g = Game::open(std::process::id(), base).unwrap();
        let names = ["ClearSkies", "LightCloud", "HeavyCloud", "LightWind", "LightRain", "HeavyRain", "Storm", "Fog", "Curse", "HereAndThere", "SnowStorm"];
        let all: Vec<_> = CHEATS.iter().filter(|c| c.id.starts_with("weather_")).collect();
        assert_eq!(all.len(), names.len());
        unsafe {
            put(base, IL2CPP_STRING_NEW, &[0x48, 0x89, 0xC8, 0xC3]); // return 引数
            put(base, SET_WEATHER, &[0x48, 0x89, 0x11, 0xC3]); // *this = 名前
            put(base, 0x51ee289, &[0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x89, 0xCB]);
            put(base, 0x51ee291, all[0].patches[0].old);
            put(base, 0x51ee298, &[0x48, 0x89, 0xC8, 0x48, 0x83, 0xC4, 0x30, 0x5B, 0xC3]);
            let f: extern "system" fn(*const usize) -> usize = mem::transmute(base.wrapping_add(0x51ee289));
            let mk = |s: &str| {
                let mut v = vec![0u8; 0x10];
                v.extend((s.len() as u32).to_le_bytes());
                for u in s.encode_utf16() { v.extend(u.to_le_bytes()); }
                v
            };
            for (c, n) in all.iter().zip(names) {
                assert!(g.set(c, true));
                for now in names.iter().copied().map(Some).chain([None]) {
                    let cur = now.map(mk);
                    let (mut client, mut prof, mut world, mut over) = ([0usize; 0x40], [0usize; 0x40], [0usize; 0x40], [0usize; 4]);
                    client[0xF0 / 8] = 0x1234;
                    assert_eq!(f(client.as_ptr()), 0x1234); // Profile なし
                    client[0xB8 / 8] = prof.as_ptr() as usize;
                    assert_eq!(f(client.as_ptr()), 0x1234); // World なし
                    prof[0x30 / 8] = world.as_ptr() as usize;
                    prof[0x190 / 8] = over.as_mut_ptr() as usize;
                    world[0xE0 / 8] = cur.as_ref().map_or(0, |v| v.as_ptr() as usize);
                    std::hint::black_box((&mut client, &mut prof, &mut world));
                    assert_eq!(f(client.as_ptr()), 0x1234);
                    let set = std::ptr::read_volatile(&over[0]);
                    if now == Some(n) { assert_eq!(set, 0); }
                    else { assert_eq!(std::ffi::CStr::from_ptr(set as *const _).to_str().unwrap(), n); }
                }
                assert!(g.set(c, false));
            }
        }
    }

    #[test]
    fn speed_is_doubled() {
        let base = sandbox(0x1674000, 0x16c9000);
        let g = Game::open(std::process::id(), base).unwrap();
        let c = CHEATS.iter().find(|c| c.id == "move_speed").unwrap();
        unsafe {
            // 地上: push rbx ; push rdi ; mov rdi,rcx ; … ; pop rdi ; pop rbx ; ret
            put(base, 0x16744d3, &[0x53, 0x57, 0x48, 0x89, 0xCF]);
            put(base, 0x16744d8, c.patches[0].old);
            put(base, 0x16744e0, &[0x5F, 0x5B, 0xC3]);
            // 水中: sub rsp,98h ; mov rax,rcx ; … ; movsd xmm1,[rsp+80h] ; movsd [rax],xmm1 ; add rsp,98h ; ret
            put(base, 0x16c8b4a, &[0x48, 0x81, 0xEC, 0x98, 0, 0, 0, 0x48, 0x89, 0xC8]);
            put(base, 0x16c8b54, c.patches[1].old);
            put(base, 0x16c8b61, &[0xF2, 0x0F, 0x10, 0x8C, 0x24, 0x80, 0, 0, 0, 0xF2, 0x0F, 0x11, 0x08, 0x48, 0x81, 0xC4, 0x98, 0, 0, 0, 0xC3]);
            for entry in [0x16744d3usize, 0x16c8b4a] {
                let f: extern "system" fn(*mut f32) = mem::transmute(base.wrapping_add(entry));
                for on in [false, true, false] {
                    assert!(g.set(c, on));
                    let mut v = [1.5f32, -2.0, 3.25, 7.0];
                    f(v.as_mut_ptr());
                    assert_eq!(std::hint::black_box(v), if on { [3.0, -4.0, 6.5, 7.0] } else { [1.5, -2.0, 3.25, 7.0] });
                }
            }
        }
    }

    /// 選択中でも選べるのは CanSelectObject 経由のときだけで、レジスタも壊さないことを確かめる。
    #[test]
    fn select_object_while_holding_item() {
        let base = sandbox(0xe51000, 0xe52000);
        let g = Game::open(std::process::id(), base).unwrap();
        let c = CHEATS.iter().find(|c| c.id == "free_edit").unwrap();
        let ps: Vec<_> = c.patches.iter().filter(|p| (0xe51000..0xe52000).contains(&p.rva)).collect();
        assert_eq!(ps.len(), 2);
        unsafe {
            // CanSelectObject: push rdi ; sub rsp,20h ; mov [rsp+30h],rbx ; mov ebx,edx ; nop
            put(base, 0xe51183, &[0x57, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0x5C, 0x24, 0x30, 0x8B, 0xDA]);
            put(base, 0xe51147, &[0x48, 0x83, 0xC4, 0x20, 0x5F, 0xC3]);
            put(base, 0xe5118f, ps[0].old);
            // CanSelectItem: push rbp ; push rsi ; push rdi ; sub rsp,30h ; cmp edx,5 ; jmp e512ac
            put(base, 0xe511b0, &[0x55, 0x56, 0x57, 0x48, 0x83, 0xEC, 0x30, 0x83, 0xFA, 0x05, 0xE9, 0xED, 0, 0, 0]);
            put(base, 0xe512ac, ps[1].old);
            put(base, 0xe512b2, &[0xB8, 1, 0, 0, 0, 0x48, 0x83, 0xC4, 0x30, 0x5F, 0x5E, 0x5D, 0xC3]);
            put(base, 0xe51525, &[0x31, 0xC0, 0x48, 0x83, 0xC4, 0x30, 0x5F, 0x5E, 0x5D, 0xC3]);
            // 呼び出し側: rbx と rdi が保たれたときだけ戻り値を返す
            let obj: extern "system" fn(usize, u32) -> u32 = mem::transmute(base.wrapping_add(0xe51183));
            let item: extern "system" fn(usize, u32) -> u32 = mem::transmute(base.wrapping_add(0xe511b0));
            for on in [false, true, false] {
                for p in &ps { assert!(if on { g.enable(p) } else { g.write(p.rva, p.old) }); }
                assert_eq!((obj(0, 5), obj(0, 6)), (1, on as u32));
                assert_eq!((item(0, 5), item(0, 6)), (1, 0));
            }
        }
    }

    /// 対象の手順だけに達成判定を呼び、途中のデータが欠けていても落ちないことを確かめる。
    #[test]
    fn tracked_mission_advances_only_target_steps() {
        type O = [usize; 0x20];
        let list = |items: &[usize]| -> usize {
            let mut arr = vec![0usize; 4];
            arr.extend(items);
            let mut l: O = [0; 0x20];
            l[2] = arr.leak().as_ptr() as usize;
            l[3] = items.len();
            let mut r: O = [0; 0x20];
            r[2] = Box::leak(Box::new(l)).as_ptr() as usize;
            Box::leak(Box::new(r)).as_ptr() as usize
        };
        let obj = |fs: &[(usize, usize)]| -> usize {
            let mut o: O = [0; 0x20];
            for &(off, v) in fs { o[off / 8] = v; }
            Box::leak(Box::new(o)).as_ptr() as usize
        };
        static CALLS: std::sync::Mutex<Vec<[usize; 5]>> = std::sync::Mutex::new(vec![]);
        extern "system" fn advance(this: usize, cond: u32, slot: usize, name: usize, method: usize) -> usize {
            CALLS.lock().unwrap().push([this, cond as usize, slot, name, method]);
            0
        }
        let base = sandbox(0xc02000, 0x4d03000);
        let g = Game::open(std::process::id(), base).unwrap();
        let c = CHEATS.iter().find(|c| c.id == "skip_menu_steps").unwrap();
        let ret = |rva: usize, v: usize| unsafe {
            let mut b = vec![0x48, 0xB8];
            b.extend(v.to_le_bytes());
            b.push(0xC3);
            put(base, rva, &b);
        };
        let objective = |status: usize, kind: usize, name: usize| obj(&[(0x28, status), (0x80, obj(&[(0x48, kind), (0x30, name)]))]);
        let sub = |v: &[usize]| obj(&[(0x18, list(v))]);
        let step = obj(&[(0x18, list(&[
            sub(&[objective(1, 0xCF, 11), objective(0, 0xCF, 12), objective(3, 0x8C, 13), objective(2, 0x10, 14)]),
            0, sub(&[]), obj(&[]),
            sub(&[0, obj(&[(0x28, 1)]), objective(2, 0x8C, 15)]),
        ]))]);
        unsafe {
            // push rbx ; sub rsp,20h ; mov rbx,rcx ; xor ecx,ecx ; call … ; add rsp,20h ; pop rbx ; ret
            put(base, 0xc0dea0, &[0x53, 0, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCB, 0x31, 0xC9]);
            put(base, 0xc0dea0, &[0x40, 0x53]);
            put(base, 0xc0deab, c.patches[0].old);
            put(base, 0xc0deb0, &[0x48, 0x83, 0xC4, 0x20, 0x5B, 0xC3]);
            ret(0xc02ed0, 0x77);
            let mut b = vec![0x48, 0xB8];
            b.extend((advance as *const () as usize).to_le_bytes());
            b.extend([0xFF, 0xE0]);
            put(base, 0xc12ff0, &b);
            let f: extern "system" fn(usize, usize) -> usize = mem::transmute(base.wrapping_add(0xc0dea0));
            let (world, slot) = (obj(&[]), obj(&[]));
            let profile = obj(&[(0x30, world)]);
            let track = |case: usize| obj(&[(0x18, obj(&[(0x18, 5)])), (0x20, case)]);
            let run = |on, act, p, s, st| {
                assert!(g.set(c, on));
                ret(0xc02e10, p);
                ret(0x4d02ed0, s);
                ret(0x4481090, st);
                CALLS.lock().unwrap().clear();
                assert_eq!(f(9, act), 0x77);
                CALLS.lock().unwrap().clone()
            };
            assert_eq!(run(true, track(1), profile, slot, step), [[9, 0xD, slot, 11, 0], [9, 0xE, slot, 15, 0]]);
            for (on, act, p, s, st) in [
                (false, track(1), profile, slot, step), (true, 0, profile, slot, step), (true, track(2), profile, slot, step),
                (true, obj(&[(0x20, 1)]), profile, slot, step), (true, track(1), 0, slot, step), (true, track(1), obj(&[]), slot, step),
                (true, track(1), profile, 0, step), (true, track(1), profile, slot, 0), (true, track(1), profile, slot, obj(&[])),
            ] { assert!(run(on, act, p, s, st).is_empty()); }
        }
    }

    /// 対象の ID だけを正しい個数で足し、途中のデータが欠けていても落ちないことを確かめる。
    #[test]
    fn get_all_adds_only_matching_items() {
        use std::sync::Mutex;
        static ITEMS: Mutex<Vec<usize>> = Mutex::new(vec![]); // 配列オブジェクト
        static ADDED: Mutex<Vec<(usize, u32, i32, usize, usize)>> = Mutex::new(vec![]);
        static TYPE: Mutex<u32> = Mutex::new(0);
        extern "system" fn all_by_type(db: usize, t: u32, m: usize) -> usize {
            assert_eq!((db, m), (0xDB, 0));
            *TYPE.lock().unwrap() = t;
            let v = ITEMS.lock().unwrap();
            if v.is_empty() { 0 } else { v.as_ptr() as usize }
        }
        extern "system" fn add(c: usize, id: u32, n: i32, ct: usize, m: usize) -> usize {
            ADDED.lock().unwrap().push((c, id, n, ct, m));
            0
        }
        // 所持数 = ID の下3桁
        extern "system" fn amount(player: usize, id: u32, state: usize, m: usize) -> u32 {
            assert_eq!((player, state, m), (0x9A, 0, 0));
            id % 1000 + if id % 1000 == 999 { 1 } else { 0 }
        }
        let base = sandbox(0xc02000, 0x6ba4000);
        let g = Game::open(std::process::id(), base).unwrap();
        let jump = |rva: usize, f: usize| unsafe {
            let mut b = vec![0x48, 0xB8];
            b.extend(f.to_le_bytes());
            b.extend([0xFF, 0xE0]);
            put(base, rva, &b);
        };
        let ret = |rva: usize, v: usize| unsafe {
            let mut b = vec![0x48, 0xB8];
            b.extend(v.to_le_bytes());
            b.push(0xC3);
            put(base, rva, &b);
        };
        jump(0x426af10, all_by_type as *const () as usize);
        jump(0x5206a30, add as *const () as usize);
        jump(0x4cd3410, amount as *const () as usize);
        let (mut client, mut prof) = ([0usize; 0x40], [0usize; 0x10]);
        prof[0x28 / 8] = 0x9A;
        client[0xB8 / 8] = prof.as_ptr() as usize;
        let client_at = std::hint::black_box(&client).as_ptr() as usize;
        let ids = [
            10000048, 10000049, 10000050, 10000051, 20499999, 20500000, 20599999, 20600000, 40000000, 40000999, 49999998, 50000000, 59999999,
            60100000, 70100001, 100000001, 110000000, 120000000, 120099999, 120100000, 120300000, 120400000, 130000001, 140000001, 160000001,
            170000001, 190000001, 210000001, 2050000000, 2059999999, 2060000000u32,
        ];
        let objs: Vec<Box<[usize; 4]>> = ids.iter().map(|&i| Box::new([0, 0, 0, i as usize | 0xABCD << 32])).collect();
        let mut arr = vec![0, 0, 0, ids.len() + 1, 0]; // +18h = 長さ、+20h から要素 (先頭は null)
        arr.extend(objs.iter().map(|o| o.as_ptr() as usize));
        let want: &[(&str, u32, &[u32])] = &[
            ("get_clothing", 5, &[50000000, 59999999]), ("get_avatar", 7, &[70100001]), ("get_makeup", 14, &[140000001]), ("get_tool", 11, &[110000000]),
            ("get_furniture", 4, &[40000000, 49999998]), ("get_trimming", 16, &[160000001]), ("get_house", 2, &[20500000, 20599999]),
            ("get_environment", 6, &[60100000]), ("get_companion", 12, &[120000000, 120099999]), ("get_sidekick", 1, &[10000049, 10000050]),
            ("get_mount", 12, &[120300000]), ("get_mount_gear", 21, &[210000001]), ("get_skin", 17, &[170000001]), ("get_motif", 10, &[100000001]),
            ("get_photo", 19, &[190000001]), ("get_recipe", 205, &[2050000000, 2059999999]), ("get_memory", 13, &[130000001]),
        ];
        let all: Vec<_> = CHEATS.iter().filter(|c| c.group == crate::cheats::GET_ALL).collect();
        assert_eq!(all.len(), 17);
        assert_eq!(all.len(), want.len());
        unsafe {
            for p in all.iter().flat_map(|c| c.patches) { put(base, p.rva, p.old); }
            // push r14 ; sub rsp,20h ; mov r14,rcx ; jmp ; … ; lea rax,[rcx+rdx] ; add rax,r8 ; add rsp,20h ; pop r14 ; ret
            put(base, 0x6ba2a0d, &[0x41, 0x56, 0x48, 0x83, 0xEC, 0x20, 0x49, 0x89, 0xCE]);
            put(base, 0x6ba2a1e, &[0x48, 0x8D, 0x04, 0x11, 0x4C, 0x01, 0xC0, 0x48, 0x83, 0xC4, 0x20, 0x41, 0x5E, 0xC3]);
            let f: extern "system" fn(usize) -> usize = mem::transmute(base.wrapping_add(0x6ba2a0d));
            let run = |c: usize, db: usize, items: &[usize]| {
                ret(0xc02d60, c);
                ret(0x426e1c0, db);
                *ITEMS.lock().unwrap() = items.to_vec();
                ADDED.lock().unwrap().clear();
                assert_eq!(f(0x5151), 0x5151);
                ADDED.lock().unwrap().clone()
            };
            for (c, w) in all.iter().zip(want) {
                assert_eq!(c.id, w.0);
                assert!(run(client_at, 0xDB, &arr).is_empty());
                assert!(g.set(c, true));
                let n = |id: u32| if c.id == "get_furniture" { 999 - (id % 1000) as i32 } else { 1 };
                assert_eq!(run(client_at, 0xDB, &arr), w.2.iter().map(|&i| (client_at, i, n(i), 0, 0)).collect::<Vec<_>>(), "{}", c.id);
                assert_eq!(*TYPE.lock().unwrap(), w.1);
                assert!(run(0, 0xDB, &arr).is_empty());
                assert!(run(client_at, 0, &arr).is_empty());
                assert!(run(client_at, 0xDB, &[]).is_empty());
                assert!(run(client_at, 0xDB, &[0, 0, 0, 0, 0]).is_empty());
                assert!(g.set(c, false));
            }
            // 思い出: 欠片の数から全部のビットを立てる。データがなければ今回の欠片だけ足す。
            let m = all.last().unwrap();
            let p = m.patches.last().unwrap();
            // push rsi ; push rdi ; sub rsp,28h ; mov edi,ecx ; mov esi,edx ; mov eax,r8d ; jmp 4cdba46
            put(base, 0x4cdba2b, &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x89, 0xCF, 0x89, 0xD6, 0x44, 0x89, 0xC0, 0xEB, 0x0C]);
            put(base, 0x4cdba4b, &[0x44, 0x89, 0xC0, 0x48, 0x83, 0xC4, 0x28, 0x5F, 0x5E, 0xC3]);
            let or: extern "system" fn(u32, u32, u32) -> u32 = mem::transmute(base.wrapping_add(0x4cdba2b));
            assert_eq!(or(7, 4, 1), 5);
            assert!(g.enable(p));
            ret(0x426e1c0, 0xDB);
            for (n, mask) in [(1, 1), (9, 0x1FF), (32, u32::MAX)] {
                let mut d = [0usize; 0x10];
                d[0x68 / 8] = n;
                ret(0x426c3a0, std::hint::black_box(&d).as_ptr() as usize);
                assert_eq!(or(7, 1, 0), mask);
            }
            ret(0x426c3a0, 0);
            assert_eq!(or(7, 4, 1), 4);
            ret(0x426e1c0, 0);
            assert_eq!(or(7, 4, 1), 4);
        }
    }
}
