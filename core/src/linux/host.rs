//! Starting programs that belong to the desktop rather than to DL.
use std::{ffi::{OsStr,OsString},os::unix::process::CommandExt,path::{Path,PathBuf},process::{Command,Stdio}};

/// The AppImage this process runs from. APPIMAGE alone is not enough: a terminal opened by
/// another AppImage passes its own value on.
pub fn appimage()->Option<PathBuf>{
    let mount=PathBuf::from(std::env::var_os("APPDIR")?);
    let file=PathBuf::from(std::env::var_os("APPIMAGE")?);
    (mount.is_absolute() && file.is_absolute() && file.is_file() && std::env::current_exe().ok()?.starts_with(&mount)).then_some(file)
}
/// The file to start again later: the AppImage itself, not its temporary mount.
pub fn program()->std::io::Result<PathBuf>{appimage().map_or_else(std::env::current_exe,Ok)}

/// Drop list entries inside the AppImage mount. None when nothing else is left.
fn outside(value:&OsStr,mount:&Path)->Option<OsString>{
    let kept:Vec<_>=std::env::split_paths(value).filter(|p|!p.as_os_str().is_empty() && !p.starts_with(mount)).collect();
    if kept.is_empty(){None}else{std::env::join_paths(kept).ok()}
}
/// A host command in its own process group and without the libraries and paths of the AppImage.
pub fn command(program:impl AsRef<OsStr>)->Command{
    let mut command=Command::new(program);
    command.process_group(0).stdin(Stdio::null());
    if appimage().is_some() && let Some(mount)=std::env::var_os("APPDIR").map(PathBuf::from){
        let text=mount.to_string_lossy().into_owned();
        for (name,value) in std::env::vars_os(){
            if !value.to_string_lossy().contains(&text){continue}
            match outside(&value,&mount){Some(v)=>command.env(name,v),None=>command.env_remove(name)};
        }
        for name in ["APPDIR","APPIMAGE","ARGV0","OWD","GDK_BACKEND","GTK_THEME"]{command.env_remove(name);}
    }
    command
}

#[test]
fn appimage_paths_do_not_reach_other_programs(){
    let mount=Path::new("/tmp/.mount_DL");
    assert_eq!(outside(OsStr::new("/tmp/.mount_DL/usr/lib:/usr/lib:"),mount),Some("/usr/lib".into()));
    assert_eq!(outside(OsStr::new("/tmp/.mount_DL/usr/lib"),mount),None);
}
