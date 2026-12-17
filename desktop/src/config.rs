use anyhow::{Context,Result,ensure};
use dl_core::{flags,profiles::Library};
use serde::{Deserialize,Serialize};
use std::{collections::BTreeSet,path::PathBuf};

#[derive(Deserialize,Serialize,Clone)]
#[serde(deny_unknown_fields,rename_all="camelCase")]
pub struct Preferences {
    theme:String,accent:String,intensity:u8,blur:u8,opaque:bool,motion:bool,performance:bool,
    pub auto_update:bool,pub tray:bool,close:bool,pub remember:bool,notifications:bool,
    pub startup:bool,pub record:bool,collapsed:bool,
    #[serde(default)] pub deepbind:bool,
    #[serde(default="yes")] pub dl_updates:bool
}
fn yes()->bool{true}
impl Default for Preferences {
    fn default()->Self {Self{theme:"Dark".into(),accent:"#e0907a".into(),intensity:68,blur:16,
        opaque:false,motion:false,performance:false,auto_update:true,tray:false,close:false,
        remember:true,notifications:true,startup:false,record:false,collapsed:false,deepbind:false,dl_updates:true}}
}

#[derive(Deserialize,Serialize,Clone,Default)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub library:Library,pub settings:Preferences,pub parent:Option<PathBuf>,
    pub blocked:BTreeSet<String>,pub checked:Option<u64>,
    #[serde(default)] pub deepbind:Option<PathBuf>,
    #[serde(default)] pub programs:Vec<Program>
}

#[derive(Deserialize,Serialize,Clone)]
#[serde(deny_unknown_fields)]
pub struct Program {pub path:PathBuf,pub enabled:bool}

impl Config {
    /// Settings saved with the former teal default follow the new default accent.
    pub fn migrate(&mut self) {
        if self.settings.accent.eq_ignore_ascii_case("#76e5c4") {self.settings.accent=Preferences::default().accent}
    }

    pub fn validate(&self)->Result<()> {
        self.library.validate()?;
        let p=&self.settings;
        ensure!(matches!(p.theme.as_str(),"Dark"|"Light"|"System"),"Unsupported theme");
        ensure!(p.accent.len()==7 && p.accent.starts_with('#') && p.accent.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit),"Invalid accent color");
        ensure!(p.intensity<=100 && p.blur<=30,"Appearance out of range");
        ensure!(!p.close || (!p.tray && !p.record),"Close after launching conflicts with tray or recording");
        ensure!(!p.deepbind || self.deepbind.is_some(),"Choose the Deepbind program first");
        ensure!(self.programs.len()<=crate::companion::PROGRAM_LIMIT,"Up to 8 extra programs");
        ensure!(self.blocked.iter().all(|id|flags::registry().items.iter().any(|g|g.ids.contains(id))),"Unrecognized compatibility record");
        Ok(())
    }

    pub fn launch_profile(&self,name:Option<&str>)->Result<dl_core::profiles::Profile>{
        let p=match name{
            Some(n)=>self.library.profiles.iter().find(|p|p.name==n).context("Choose an existing launch profile")?,
            None=>self.library.selected()?
        };
        p.validate()?;
        ensure!(p.flags.keys().all(|k|!self.blocked.contains(k)),"This profile contains a setting missing from the last allowlist check. Disable it or choose Default.");
        Ok(p.clone())
    }
}
