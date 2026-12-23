//! Linux path rules: absolute paths without links or parent steps.
use anyhow::{Context,Result,ensure};
use std::{fs,path::{Component,Path,PathBuf}};

/// The per-user data folder. Resolved first, because some distributions reach /home through a link.
pub fn local()->Result<PathBuf>{
    let given=|name:&str|std::env::var_os(name).map(PathBuf::from).filter(|p|p.is_absolute());
    let data=match given("XDG_DATA_HOME"){Some(p)=>p,None=>user()?.join(".local/share")};
    resolve(&data)
}
pub fn user()->Result<PathBuf>{std::env::home_dir().filter(|p|p.is_absolute()).context("The home folder is unavailable")}

/// Resolve links in the part of a path that exists and keep the rest as written.
pub(crate) fn resolve(p:&Path)->Result<PathBuf>{
    let real=p.ancestors().find(|a|a.exists()).context("This location is unavailable")?;
    let rest=p.strip_prefix(real)?;
    let real=real.canonicalize()?;
    Ok(if rest.as_os_str().is_empty(){real}else{real.join(rest)})
}
/// A path picked in a native dialog, without links.
pub fn chosen(p:PathBuf)->Result<PathBuf>{
    ensure!(p.is_absolute(),"Use an absolute local path");
    p.canonicalize().context("The chosen location is unavailable")
}
pub fn safe(p:&Path)->Result<()>{
    ensure!(p.is_absolute(),"Use an absolute local path");
    ensure!(!p.components().any(|c|c==Component::ParentDir),"Parent paths are not allowed");
    for part in p.ancestors(){
        match fs::symlink_metadata(part){
            Ok(m)=>ensure!(!is_link(&m),"Links are not allowed in DL storage"),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>(),
            Err(e)=>return Err(e.into())
        }
    }
    Ok(())
}
pub(crate) fn is_link(m:&fs::Metadata)->bool{m.file_type().is_symlink()}
/// Move a finished temporary file over its destination and flush the folder entry.
pub(crate) fn replace(temp:&Path,p:&Path)->Result<()>{
    fs::rename(temp,p)?;
    if let Some(dir)=p.parent(){fs::File::open(dir)?.sync_all()?}
    Ok(())
}
pub fn strict_child(path:&Path,base:&Path)->bool{path.starts_with(base)}
