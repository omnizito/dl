use anyhow::{ensure,Result,Context};
use std::{fs::{self,OpenOptions},io::{Write,Read},path::Path,sync::atomic::{AtomicU64,Ordering}};
use serde::{de::DeserializeOwned,Serialize};

pub use crate::paths::*;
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
        replace(&temp,p)
    })();
    if result.is_err(){let _=fs::remove_file(temp);}
    result
}
pub fn write(p:&Path,data:&impl Serialize)->Result<()>{atomic(p,&serde_json::to_vec_pretty(data)?)}
pub fn now()->u64{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64}
/// Bytes under a path without following links or junctions.
pub fn size(p:&Path)->u64{
    let Ok(m)=fs::symlink_metadata(p) else {return 0};
    if is_link(&m) {return 0}
    if m.is_dir(){p.read_dir().map(|d|d.flatten().map(|e|size(&e.path())).sum()).unwrap_or(0)}else{m.len()}
}
pub fn clear_tree(p:&Path)->Result<()>{
    safe(p)?;
    if p.try_exists()?{fs::remove_dir_all(p)?;}
    Ok(())
}
