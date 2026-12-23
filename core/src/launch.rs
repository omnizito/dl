use std::{process::{Child,Command},fs::OpenOptions,os::windows::fs::OpenOptionsExt};
use anyhow::{Result,ensure,Context};
use windows_sys::Win32::{System::Diagnostics::ToolHelp::*,Foundation::{CloseHandle,INVALID_HANDLE_VALUE},Storage::FileSystem::FILE_SHARE_READ};
use crate::{install::{Installation,PLAYER},integrity,matchmaking::ServerId,version::Version};
pub const LINK:&str="roblox://placeId=4111023553";
const SERVER_LINK:&str="roblox://experiences/start?placeId=4111023553&gameInstanceId=";
pub fn is_player(name:&str)->bool{
    ["RobloxPlayerBeta.exe","RobloxPlayerBeta64.exe","Windows10Universal.exe","RobloxPlayerInstaller.exe"].iter().any(|s|name.eq_ignore_ascii_case(s))
}
/// True when any running process image matches the predicate.
pub fn any_process(matches:impl Fn(&str)->bool)->Result<bool>{
    unsafe{
        let snap=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0);
        ensure!(snap!=INVALID_HANDLE_VALUE,"Cannot check running processes");
        let mut entry=PROCESSENTRY32W{dwSize:size_of::<PROCESSENTRY32W>() as u32,..Default::default()};
        let mut ok=Process32FirstW(snap,&mut entry);
        let mut found=false;
        while ok!=0{
            let name=String::from_utf16_lossy(&entry.szExeFile);
            if matches(name.trim_end_matches('\0')){found=true;break}
            ok=Process32NextW(snap,&mut entry);
        }
        let status=windows_sys::Win32::Foundation::GetLastError();
        CloseHandle(snap);
        ensure!(found || status==windows_sys::Win32::Foundation::ERROR_NO_MORE_FILES,"Could not read the process list");
        Ok(found)
    }
}
/// True when a process with this program's file name is running.
pub fn running(path:&std::path::Path)->Result<bool>{
    let name=path.file_name().and_then(|n|n.to_str()).context("Unsupported file name")?;
    any_process(|running|running.eq_ignore_ascii_case(name))
}
pub fn require_idle()->Result<()>{
    let busy=any_process(is_player).context("Could not verify single-instance status")?;
    ensure!(!busy,"Close the running Roblox Player before continuing.");
    Ok(())
}
pub fn start(installation:&Installation,build:&Version,server:Option<&ServerId>)->Result<Child>{
    ensure!(installation.current()?.as_ref()==Some(build),"The active version changed");
    let dir=installation.dir(build)?;let exe=dir.join(PLAYER);
    let _locked=OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&exe)?;
    integrity::publisher(&exe)?;
    require_idle()?;
    // Forward only the fixed app deep link, with a validated server ID when one was chosen. Never accept browser launch tickets.
    player_command(&dir,server).spawn().context("Windows could not start the dedicated Player")
}
fn player_command(dir:&std::path::Path,server:Option<&ServerId>)->Command {
    let mut command=Command::new(dir.join(PLAYER));
    let link=server.map_or(LINK.into(),|id|format!("{SERVER_LINK}{}",id.as_str()));
    command.current_dir(dir).args(["--app","--deeplink",&link]);
    command
}
#[test]
fn fixed_destination_only() {
    let dir=std::path::Path::new(r"C:\DL\Versions\version-0123456789abcdef");
    let cmd=player_command(dir,None);
    assert_eq!(cmd.get_program(),dir.join(PLAYER));
    assert_eq!(cmd.get_current_dir(),Some(dir));
    assert_eq!(cmd.get_args().collect::<Vec<_>>(),["--app","--deeplink","roblox://placeId=4111023553"]);
    let id=ServerId::parse("00000000-0000-4000-8000-00000000000a").unwrap();
    assert_eq!(player_command(dir,Some(&id)).get_args().last().unwrap(),"roblox://experiences/start?placeId=4111023553&gameInstanceId=00000000-0000-4000-8000-00000000000a");
}
