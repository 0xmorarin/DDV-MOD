//! オン/オフの保存 (%APPDATA%\DDV-MOD\state.txt、1行に id=0/1)。
use crate::cheats::{CHEATS, GET_ALL};
use std::{fs, io, path::{Path, PathBuf}};

pub fn path() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("DDV-MOD").join("state.txt")
}
/// 保存値がないときにオンにする項目 (Switch 版で常に有効だったもの)
const DEFAULT_ON: &[&str] = &["grid_keep"];

pub fn load(p: &Path) -> Vec<bool> {
    let s = fs::read_to_string(p).unwrap_or_default();
    let get = |id| s.lines().filter_map(|l| l.trim().split_once('=')).find(|l| l.0 == id).map(|l| l.1 == "1");
    CHEATS.iter().map(|c| get(c.id).unwrap_or(DEFAULT_ON.contains(&c.id)) && c.group != GET_ALL).collect()
}
/// 「全アイテムを入手」は元に戻せないので保存しない。
pub fn save(p: &Path, on: &[bool]) -> io::Result<()> {
    if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
    let s: String = CHEATS.iter().zip(on).filter(|(c, _)| c.group != GET_ALL).map(|(c, &o)| format!("{}={}\n", c.id, o as u8)).collect();
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, s)?;
    fs::rename(tmp, p)
}

#[test]
fn roundtrip() {
    let p = std::env::temp_dir().join(format!("ddv-mod-test-{}", std::process::id())).join("state.txt");
    assert!(load(&p).iter().zip(CHEATS).all(|(&x, c)| x == (c.id == "grid_keep")));
    let v: Vec<bool> = (0..CHEATS.len()).map(|i| i % 2 == 0).collect();
    save(&p, &v).unwrap();
    let kept: Vec<bool> = v.iter().zip(CHEATS).map(|(&x, c)| x && c.group != GET_ALL).collect();
    assert_ne!(kept, v);
    assert_eq!(load(&p), kept);
    save(&p, &vec![false; v.len()]).unwrap();
    assert!(load(&p).iter().all(|x| !x));
    fs::remove_dir_all(p.parent().unwrap()).unwrap();
}
