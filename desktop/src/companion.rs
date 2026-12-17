//! Optional Deepbind companion. Its path comes only from a native file dialog or a fixed
//! install location, never from IPC. DL starts it without arguments and never changes it.
use anyhow::{Context,Result,ensure};
use dl_core::{launch,storage};
use std::path::{Path,PathBuf};

pub fn accepted(path:&Path)->Result<()>{
    ensure!(path.is_absolute(),"Use an absolute local path");
    let name=path.file_name().and_then(|n|n.to_str()).context("Unsupported file name")?.to_ascii_lowercase();
    ensure!(name.starts_with("deepbind") && name.ends_with(".exe"),"Choose the Deepbind program (Deepbind*.exe)");
    ensure!(path.is_file(),"The Deepbind program was not found. Choose it again in Settings.");
    Ok(())
}

/// Look for Deepbind in the usual per-user and per-machine install folders.
pub fn detect()->Option<PathBuf>{
    let mut roots=Vec::new();
    if let Ok(local)=storage::local(){roots.push(local.join("Programs"));roots.push(local);}
    for var in ["ProgramFiles","ProgramFiles(x86)"]{
        if let Some(p)=std::env::var_os(var){roots.push(PathBuf::from(p))}
    }
    roots.into_iter().map(|root|root.join("Deepbind")).filter(|dir|dir.is_dir()).find_map(|dir|{
        let preferred=dir.join("Deepbind.exe");
        if accepted(&preferred).is_ok(){return Some(preferred)}
        std::fs::read_dir(&dir).ok()?.flatten().map(|e|e.path()).find(|p|accepted(p).is_ok())
    })
}

pub fn choose()->Result<Option<PathBuf>>{
    let mut dialog=rfd::FileDialog::new().set_title("Choose the Deepbind program").add_filter("Deepbind",&["exe"]);
    if let Some(found)=detect().as_deref().and_then(Path::parent){dialog=dialog.set_directory(found)}
    let Some(path)=dialog.pick_file() else {return Ok(None)};
    accepted(&path)?;
    Ok(Some(path))
}

/// Other programs to open with Deepwoken (Discord, OBS and so on). Any executable chosen in the
/// native dialog, except Roblox Player files and DL itself.
pub const PROGRAM_LIMIT:usize=8;
pub fn accepted_program(path:&Path)->Result<()>{
    ensure!(path.is_absolute(),"Use an absolute local path");
    let name=path.file_name().and_then(|n|n.to_str()).context("Unsupported file name")?;
    ensure!(name.to_ascii_lowercase().ends_with(".exe"),"Choose a program (.exe)");
    ensure!(!launch::is_player(name),"Roblox Player files cannot be added. DL starts the dedicated Player itself.");
    ensure!(std::env::current_exe().map_or(true,|me|me!=path),"DL cannot open itself");
    ensure!(path.is_file(),"The program {name} was not found. Choose it again in Settings.");
    Ok(())
}
pub fn choose_program()->Result<Option<PathBuf>>{
    let Some(path)=rfd::FileDialog::new().set_title("Choose a program to open with Deepwoken").add_filter("Programs",&["exe"]).pick_file() else {return Ok(None)};
    accepted_program(&path)?;
    Ok(Some(path))
}
/// Start a program unless a process with the same file name is running. Returns false when it was already open.
pub fn open_program(path:&Path)->Result<bool>{
    accepted_program(path)?;
    let name=path.file_name().and_then(|n|n.to_str()).context("Unsupported file name")?;
    if launch::any_process(|running|running.eq_ignore_ascii_case(name))?{return Ok(false)}
    crate::platform::run(path)?;
    Ok(true)
}

/// Start Deepbind unless it is already running. Returns false when it was already open.
pub fn open(path:&Path)->Result<bool>{
    accepted(path)?;
    let name=path.file_name().and_then(|n|n.to_str()).context("Unsupported file name")?;
    if launch::any_process(|running|running.eq_ignore_ascii_case(name))?{return Ok(false)}
    crate::platform::run(path)?;
    Ok(true)
}
