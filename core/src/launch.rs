use std::{process::{Child,Command},fs::OpenOptions,os::windows::fs::OpenOptionsExt};
use anyhow::{Result,ensure,Context};
use windows_sys::Win32::{System::Diagnostics::ToolHelp::*,Foundation::{CloseHandle,INVALID_HANDLE_VALUE},Storage::FileSystem::FILE_SHARE_READ};
use crate::{install::{Installation,PLAYER},integrity,version::Version};
pub const LINK:&str="roblox://placeId=4111023553";
pub fn is_player(name:&str)->bool{
    ["RobloxPlayerBeta.exe","RobloxPlayerBeta64.exe","Windows10Universal.exe","RobloxPlayerInstaller.exe"].iter().any(|s|name.eq_ignore_ascii_case(s))
}
pub fn require_idle()->Result<()>{
    unsafe{
        let snap=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0);
        ensure!(snap!=INVALID_HANDLE_VALUE,"Cannot check running Player instances");
        let mut entry=PROCESSENTRY32W{dwSize:size_of::<PROCESSENTRY32W>() as u32,..Default::default()};
        let mut ok=Process32FirstW(snap,&mut entry);
        let mut busy=false;
        while ok!=0{
            let name=String::from_utf16_lossy(&entry.szExeFile);
            if is_player(name.trim_end_matches('\0')){busy=true;break}
            ok=Process32NextW(snap,&mut entry);
        }
        let status=windows_sys::Win32::Foundation::GetLastError();
        CloseHandle(snap);
        ensure!(!busy,"Close the running Roblox Player before continuing.");
        ensure!(status==windows_sys::Win32::Foundation::ERROR_NO_MORE_FILES,"Could not verify single-instance status");
    }
    Ok(())
}
pub fn start(installation:&Installation,build:&Version)->Result<Child>{
    ensure!(installation.current()?.as_ref()==Some(build),"The active version changed");
    let dir=installation.dir(build)?;let exe=dir.join(PLAYER);
    let _locked=OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&exe)?;
    integrity::publisher(&exe)?;
    require_idle()?;
    // Forward only the fixed app deep link. Never accept browser launch tickets.
    player_command(&dir).spawn().context("Windows could not start the dedicated Player")
}
fn player_command(dir:&std::path::Path)->Command {
    let mut command=Command::new(dir.join(PLAYER));
    command.current_dir(dir).args(["--app","--deeplink",LINK]);
    command
}
#[test]
fn fixed_destination_only() {
    let dir=std::path::Path::new(r"C:\DL\Versions\version-0123456789abcdef");
    let cmd=player_command(dir);
    assert_eq!(cmd.get_program(),dir.join(PLAYER));
    assert_eq!(cmd.get_current_dir(),Some(dir));
    assert_eq!(cmd.get_args().collect::<Vec<_>>(),["--app","--deeplink","roblox://placeId=4111023553"]);
}
