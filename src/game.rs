//! ゲームのプロセスを探してメモリを読み書きする。
use crate::{cheats::Cheat, win::*};
use std::mem;

const ACCESS: u32 = 0x0008 | 0x0010 | 0x0020 | 0x0400 | 0x0010_0000; // VM_OPERATION|READ|WRITE|QUERY|SYNCHRONIZE

pub struct Game { pub h: H, pub pid: u32, pub base: usize }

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
        (!h.is_null()).then_some(Game { h, pid, base })
    }
    pub fn exited(&self) -> bool { unsafe { WaitForSingleObject(self.h, 0) == 0 } }

    fn read(&self, rva: usize, n: usize) -> Option<Vec<u8>> {
        let (mut b, mut got) = (vec![0u8; n], 0);
        let ok = unsafe { ReadProcessMemory(self.h, (self.base + rva) as _, b.as_mut_ptr() as _, n, &mut got) };
        (ok != 0 && got == n).then_some(b)
    }
    fn write(&self, rva: usize, b: &[u8]) -> bool {
        let a = (self.base + rva) as *mut _;
        unsafe {
            let (mut old, mut tmp, mut n) = (0, 0, 0);
            if VirtualProtectEx(self.h, a, b.len(), 0x40, &mut old) == 0 { return false; }
            let ok = WriteProcessMemory(self.h, a, b.as_ptr() as _, b.len(), &mut n) != 0 && n == b.len();
            VirtualProtectEx(self.h, a, b.len(), old, &mut tmp);
            FlushInstructionCache(self.h, a, b.len());
            ok
        }
    }
    pub fn state(&self, c: &Cheat) -> State {
        let mut on = 0;
        for p in c.patches {
            match self.read(p.rva, p.old.len()) {
                Some(b) if b == p.new => on += 1,
                Some(b) if b == p.old => {}
                _ => return State::Unsupported,
            }
        }
        if on == c.patches.len() { State::On } else { State::Off }
    }
    /// 全箇所が既知の状態のときだけ書き込む。途中で失敗したら元に戻す。
    pub fn set(&self, c: &Cheat, on: bool) -> bool {
        if self.state(c) == State::Unsupported { return false; }
        for p in c.patches {
            if !self.write(p.rva, if on { p.new } else { p.old }) {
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
            for p in c.patches { assert_eq!(unsafe { std::ptr::read_volatile(&buf[p.rva - lo]) }, p.new[0]); }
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
            assert_eq!(p.old.len(), p.new.len());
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
}
