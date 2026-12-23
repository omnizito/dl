use crate::{install::*,version::Version};
use anyhow::{Context,Result,ensure};
use serde_json::{json,Value};
use std::{path::Path,sync::atomic::AtomicBool};
pub type Notify<'a>=&'a dyn Fn(Value);
pub fn state(emit:Notify,phase:&str){emit(json!({"phase":phase}))}

pub struct Download<'a>{
    pub installation:&'a Installation,pub cache:&'a Path,pub cancel:&'a AtomicBool,pub emit:Notify<'a>
}
impl Download<'_>{
    /// Install, update or repair the private Sober. Flatpak checks Flathub's signature.
    pub fn run(&self,build:&Version)->Result<()>{
        let dl=self.installation;
        dl.prepare()?;
        let mut report=|line:&str|if let Some(name)=step(line){(self.emit)(json!({"phase":"Installing","name":name}))};
        let mut flatpak=|args:&[&str]|dl.run(args,self.cancel,&mut report);
        if dl.deployed(self.cancel).is_ok_and(|v|v.id==build.id){
            flatpak(&["repair","--user"])?;
            flatpak(&["install","--user","-y","--noninteractive","--reinstall",REMOTE,REFERENCE])?;
        }else{
            flatpak(&["install","--user","-y","--noninteractive","--or-update",REMOTE,REFERENCE])?;
        }
        let deployed=dl.deployed(self.cancel).context("Sober was not installed")?;
        ensure!(deployed.id==build.id,"Flathub published another update during setup. Retry to get the current release.");
        state(self.emit,"Verifying files");
        dl.commit(build)?;
        dl.verify(build,self.cancel)?;
        // Runtimes that an update left behind. A failure only costs disk space.
        let _=flatpak(&["uninstall","--user","-y","--noninteractive","--unused"]);
        Ok(())
    }
}
/// The component named by a progress line such as "Installing runtime/org.gnome.Platform/x86_64/51".
fn step(line:&str)->Option<&str>{
    let (action,reference)=line.trim().split_once(' ')?;
    if !matches!(action,"Installing"|"Updating"){return None}
    let name=reference.split('/').nth(1)?;
    Some(if name==APP{"Sober"}else{name})
}
#[test]
fn progress_lines_name_the_component(){
    assert_eq!(step("Installing app/org.vinegarhq.Sober/x86_64/stable"),Some("Sober"));
    assert_eq!(step("Updating runtime/org.gnome.Platform/x86_64/51"),Some("org.gnome.Platform"));
    assert_eq!(step("Checking remotes..."),None);
}
