use std::{fs,path::Path,process::{Child,Command,Stdio},time::{Duration,Instant}};
use anyhow::{Context,Result,ensure};
use crate::{host,install::{APP,Installation,missing},matchmaking::ServerId,storage::user,version::Version};
pub const LINK:&str="roblox://placeId=4111023553";
const SERVER_LINK:&str="roblox://experiences/start?placeId=4111023553&gameInstanceId=";

pub fn is_player(name:&str)->bool{["sober","sober_services",APP].contains(&name)}
/// True when any running process name matches the predicate. Linux keeps the first 15 bytes.
pub fn any_process(matches:impl Fn(&str)->bool)->Result<bool>{
    for entry in fs::read_dir("/proc").context("Cannot check running processes")?.flatten(){
        if !entry.file_name().as_encoded_bytes().iter().all(u8::is_ascii_digit){continue}
        // A process can end while the list is read.
        if fs::read_to_string(entry.path().join("comm")).is_ok_and(|n|matches(n.trim_end())){return Ok(true)}
    }
    Ok(false)
}
/// Application IDs of running Flatpak sandboxes, from every installation.
fn sandboxes()->Result<Vec<String>>{
    let output=host::command("flatpak").args(["ps","--columns=application"]).output().map_err(missing)?;
    ensure!(output.status.success(),"Flatpak could not list running applications");
    Ok(String::from_utf8_lossy(&output.stdout).lines().map(|l|l.trim().to_owned()).collect())
}
/// True when this program is running: by file, by name or as an exported Flatpak application.
pub fn running(path:&Path)->Result<bool>{
    let name=path.file_name().and_then(|n|n.to_str()).context("Unsupported file name")?;
    let short=&name.as_bytes()[..name.len().min(15)];
    let real=path.canonicalize().ok();
    for entry in fs::read_dir("/proc")?.flatten(){
        if real.is_some() && fs::read_link(entry.path().join("exe")).ok()==real{return Ok(true)}
        if fs::read(entry.path().join("comm")).is_ok_and(|n|n.trim_ascii_end()==short){return Ok(true)}
    }
    Ok(sandboxes().unwrap_or_default().iter().any(|id|id==name))
}
/// Any Sober counts, including the user's own: Roblox allows one Player at a time.
pub fn require_idle()->Result<()>{
    let start=Instant::now();
    while any_process(is_player)? || sandboxes().context("Could not verify single-instance status")?.iter().any(|id|id==APP){
        // Flatpak lists a sandbox for about a second after it closed.
        ensure!(start.elapsed()<Duration::from_secs(3),"Close the running Roblox Player before continuing.");
        std::thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}
pub fn start(installation:&Installation,build:&Version,server:Option<&ServerId>)->Result<Child>{
    ensure!(installation.current()?.as_ref()==Some(build),"The active version changed");
    ensure!(installation.ready(build),"Repair the dedicated Player");
    require_idle()?;
    player_command(installation,server).spawn().map_err(missing)
}
/// Forward only the fixed app deep link, with a validated server ID when one was chosen.
/// Never accept browser launch tickets. The output is dropped, not read.
fn player_command(installation:&Installation,server:Option<&ServerId>)->Command{
    let link=server.map_or(LINK.into(),|id|format!("{SERVER_LINK}{}",id.as_str()));
    let mut command=installation.flatpak();
    command.env("HOME",installation.home()).stdout(Stdio::null()).stderr(Stdio::null())
        .args(["run","--user","--branch=stable",APP,&link]);
    // X11 looks for this file in the home folder, which is replaced above.
    if std::env::var_os("XAUTHORITY").is_none() && let Some(file)=user().ok().map(|h|h.join(".Xauthority")).filter(|f|f.is_file()){command.env("XAUTHORITY",file);}
    command
}
#[test]
fn fixed_destination_only(){
    let dl=Installation::checked("/x/DL-Roblox".into(),&[]).unwrap();
    let args=|server:Option<&ServerId>|player_command(&dl,server).get_args().map(|a|a.to_str().unwrap().to_owned()).collect::<Vec<_>>();
    assert_eq!(player_command(&dl,None).get_program(),"flatpak");
    assert_eq!(args(None),["run","--user","--branch=stable","org.vinegarhq.Sober","roblox://placeId=4111023553"]);
    let id=ServerId::parse("00000000-0000-4000-8000-00000000000a").unwrap();
    assert_eq!(args(Some(&id)).last().unwrap(),"roblox://experiences/start?placeId=4111023553&gameInstanceId=00000000-0000-4000-8000-00000000000a");
    let command=player_command(&dl,None);
    let env=|name:&str|command.get_envs().find(|(k,_)|*k==name).and_then(|(_,v)|v).map(|v|v.to_owned());
    assert_eq!(env("HOME").unwrap(),"/x/DL-Roblox/home");
    assert_eq!(env("FLATPAK_USER_DIR").unwrap(),"/x/DL-Roblox/flatpak");
}
