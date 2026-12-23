//! Windows path rules: local disks only, no links or junctions.
use anyhow::{ensure,Result,Context};
use std::{fs,path::{Path,PathBuf},os::windows::{fs::MetadataExt,ffi::OsStrExt}};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT,MoveFileExW,MOVEFILE_REPLACE_EXISTING,MOVEFILE_WRITE_THROUGH};

pub fn wide(s:impl AsRef<std::ffi::OsStr>)->Vec<u16>{s.as_ref().encode_wide().chain([0]).collect()}
pub fn local()->Result<PathBuf>{Ok(PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Local AppData is unavailable")?))}
pub fn safe(p:&Path)->Result<()> {
    use std::path::{Component, Prefix};
    ensure!(p.is_absolute() && matches!(p.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))), "Use an absolute local path");
    for c in p.components() {
        match c {
            Component::Normal(name) => {
                let part = name.to_string_lossy();
                ensure!(!part.contains([':', '\0']) && !part.ends_with(['.', ' ']), "Ambiguous Windows path");
            }
            Component::ParentDir => anyhow::bail!("Parent paths are not allowed"),
            _ => {}
        }
    }
    for part in p.ancestors() {
        match fs::symlink_metadata(part) {
            Ok(m)=>ensure!(!is_link(&m),"Links and junctions are not allowed in DL storage"),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>(),
            Err(e)=>return Err(e.into())
        }
    }
    Ok(())
}
pub(crate) fn is_link(m:&fs::Metadata)->bool{m.file_attributes()&FILE_ATTRIBUTE_REPARSE_POINT!=0}
/// Move a finished temporary file over its destination.
pub(crate) fn replace(temp:&Path,p:&Path)->Result<()>{
    if unsafe{MoveFileExW(wide(temp).as_ptr(),wide(p).as_ptr(),MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH)}==0{return Err(std::io::Error::last_os_error().into())}
    Ok(())
}
/// A path picked in a native dialog. Windows checks it as given.
pub fn chosen(p:PathBuf)->Result<PathBuf>{Ok(p)}
pub fn strict_child(path:&Path,base:&Path)->bool{
    let key=|p:&Path|p.to_string_lossy().trim_start_matches(r"\\?\").replace('/',"\\").trim_end_matches('\\').to_lowercase();
    let (a,b)=(key(path),key(base));a==b||a.starts_with(&(b+"\\"))
}
