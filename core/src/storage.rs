use anyhow::{ensure,Result,Context};
use std::{fs::{self,OpenOptions},io::{Write,Read},path::{Path,PathBuf},os::windows::{fs::MetadataExt,ffi::OsStrExt},sync::atomic::{AtomicU64,Ordering}};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT,MoveFileExW,MOVEFILE_REPLACE_EXISTING,MOVEFILE_WRITE_THROUGH};
use serde::{de::DeserializeOwned,Serialize};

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
            Ok(m)=>ensure!(m.file_attributes()& FILE_ATTRIBUTE_REPARSE_POINT == 0,"Links and junctions are not allowed in DL storage"),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>(),
            Err(e)=>return Err(e.into())
        }
    }
    Ok(())
}
pub fn mkdir(p:&Path)->Result<()> {safe(p)?;fs::create_dir_all(p)?;safe(p)}
pub fn limited(p:&Path,limit:u64)->Result<Vec<u8>>{
    safe(p)?;let mut buf=Vec::new();fs::File::open(p)?.take(limit+1).read_to_end(&mut buf)?;
    ensure!(buf.len() as u64<=limit,"File exceeds the size limit"); Ok(buf)
}
pub fn read<T:DeserializeOwned>(p:&Path)->Result<T>{Ok(serde_json::from_slice(&limited(p,8*1024*1024)?)?)}
static SERIAL:AtomicU64=AtomicU64::new(0);
pub fn atomic(p:&Path,bytes:&[u8])->Result<()>{
    let parent=p.parent().context("No parent directory")?;mkdir(parent)?;safe(p)?;
    let temp=parent.join(format!(".dl-{}-{}-{}.tmp",std::process::id(),now(),SERIAL.fetch_add(1,Ordering::Relaxed)));
    let mut f=OpenOptions::new().create_new(true).write(true).open(&temp)?;
    let result=(||->Result<()>{
        f.write_all(bytes)?;f.sync_all()?;drop(f);
        if unsafe{MoveFileExW(wide(&temp).as_ptr(),wide(p).as_ptr(),MOVEFILE_REPLACE_EXISTING|MOVEFILE_WRITE_THROUGH)}==0{return Err(std::io::Error::last_os_error().into())}
        Ok(())
    })();
    if result.is_err(){let _=fs::remove_file(temp);}
    result
}
pub fn write(p:&Path,data:&impl Serialize)->Result<()>{atomic(p,&serde_json::to_vec_pretty(data)?)}
pub fn now()->u64{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64}
pub fn strict_child(path:&Path,base:&Path)->bool{
    let key=|p:&Path|p.to_string_lossy().trim_start_matches(r"\\?\").replace('/',"\\").trim_end_matches('\\').to_lowercase();
    let (a,b)=(key(path),key(base));a==b||a.starts_with(&(b+"\\"))
}
/// Bytes under a path without following links or junctions.
pub fn size(p:&Path)->u64{
    let Ok(m)=fs::symlink_metadata(p) else {return 0};
    if m.file_attributes()&FILE_ATTRIBUTE_REPARSE_POINT!=0 {return 0}
    if m.is_dir(){p.read_dir().map(|d|d.flatten().map(|e|size(&e.path())).sum()).unwrap_or(0)}else{m.len()}
}
pub fn clear_tree(p:&Path)->Result<()>{
    safe(p)?;
    if p.try_exists()?{fs::remove_dir_all(p)?;}
    Ok(())
}
