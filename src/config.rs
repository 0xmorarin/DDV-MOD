//! オン/オフの保存 (%APPDATA%\DDV-MOD\state.txt、1行に id=0/1)。
use crate::cheats::CHEATS;
use std::{fs, io, path::{Path, PathBuf}};

pub fn path() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("DDV-MOD").join("state.txt")
}
pub fn load(p: &Path) -> Vec<bool> {
    let s = fs::read_to_string(p).unwrap_or_default();
    CHEATS.iter().map(|c| s.lines().any(|l| l.trim().split_once('=') == Some((c.id, "1")))).collect()
}
pub fn save(p: &Path, on: &[bool]) -> io::Result<()> {
    if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
    let s: String = CHEATS.iter().zip(on).map(|(c, &o)| format!("{}={}\n", c.id, o as u8)).collect();
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, s)?;
    fs::rename(tmp, p)
}

#[test]
fn roundtrip() {
    let p = std::env::temp_dir().join(format!("ddv-mod-test-{}", std::process::id())).join("state.txt");
    assert!(load(&p).iter().all(|x| !x));
    let v: Vec<bool> = (0..CHEATS.len()).map(|i| i % 2 == 0).collect();
    save(&p, &v).unwrap();
    assert_eq!(load(&p), v);
    save(&p, &vec![false; v.len()]).unwrap();
    assert!(load(&p).iter().all(|x| !x));
    fs::remove_dir_all(p.parent().unwrap()).unwrap();
}
