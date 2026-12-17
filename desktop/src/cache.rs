//! Clean what DL itself downloaded or left behind. Only the marked dedicated installation and
//! DL's own folders are read. The standard Roblox folders, sign-in and game logs are never touched.
use super::*;
use std::path::PathBuf;

/// Files DL may remove from one of its own folders: package downloads named by their 32-digit
/// hash, DL installers it downloaded, and interrupted `.part` copies of either.
fn own_file(folder:&str,name:&str)->bool{
    let name=name.strip_suffix(".part").unwrap_or(name);
    match folder{
        "Packages"=>name.len()==32 && name.bytes().all(|c|c.is_ascii_hexdigit()),
        "Updates"=>name.strip_prefix("DL_").and_then(|n|n.strip_suffix("_x64-setup.exe")).is_some_and(|v|selfupdate::parse(v).is_some()),
        _=>false
    }
}

impl Launcher {
    fn cache_items(&self)->Result<Vec<PathBuf>>{
        let mut items=match self.location(){Ok(dl) if dl.is_owned()=>dl.leftovers()?,_=>vec![]};
        for folder in ["Packages","Updates"]{
            let dir=self.home.join(folder);
            storage::safe(&dir)?;
            if !dir.is_dir(){continue}
            for entry in dir.read_dir()?{
                let path=entry?.path();
                let name=path.file_name().and_then(|n|n.to_str()).unwrap_or_default();
                if own_file(folder,name) && storage::safe(&path).is_ok() && std::fs::symlink_metadata(&path).is_ok_and(|m|m.is_file()){items.push(path)}
            }
        }
        Ok(items)
    }

    /// Read-only: the bytes a cleanup would free.
    pub(super) fn cache_size(&self)->Result<Value>{
        let items=self.cache_items()?;
        Ok(json!({"bytes":items.iter().map(|p|storage::size(p)).sum::<u64>(),"items":items.len()}))
    }

    pub(super) fn clear_cache(&self)->Result<Value>{
        ensure!(!self.state().running,"Close the dedicated Player first");
        dl_core::launch::require_idle()?;
        let mut freed=0;
        for path in self.cache_items()?{
            let bytes=storage::size(&path);
            if path.is_dir(){storage::clear_tree(&path)?}else{storage::safe(&path)?;std::fs::remove_file(&path)?}
            freed+=bytes;
        }
        let text=format!("Freed {}",human(freed));
        self.record(&format!("Cache cleaned · {}",human(freed)));
        Ok(json!(text))
    }
}

pub fn human(bytes:u64)->String{
    let mb=bytes as f64/1048576.0;
    if mb>=1024.0{format!("{:.1} GB",mb/1024.0)}else if mb>=0.1{format!("{mb:.1} MB")}else{format!("{bytes} bytes")}
}

#[test]
fn cache_only_matches_dl_files(){
    assert!(own_file("Packages","0123456789abcdef0123456789ABCDEF"));
    assert!(own_file("Packages","0123456789abcdef0123456789abcdef.part"));
    assert!(!own_file("Packages","notes.txt"));
    assert!(own_file("Updates","DL_0.1.5_x64-setup.exe"));
    assert!(own_file("Updates","DL_0.1.5_x64-setup.exe.part"));
    assert!(!own_file("Updates","DL_x_x64-setup.exe"));
    assert!(!own_file("Updates","Roblox.exe"));
    assert!(!own_file("Logs","0123456789abcdef0123456789abcdef"));
    assert_eq!(human(0),"0 bytes");
    assert_eq!(human(5*1048576),"5.0 MB");
}
