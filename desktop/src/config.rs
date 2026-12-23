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
    #[serde(default="yes")] pub dl_updates:bool,
    /// Last DL version whose What's new page was shown.
    #[serde(default)] pub seen:String,
    /// Deepwoken Wiki module and its system-wide key.
    #[serde(default)] pub wiki:bool,
    #[serde(default="wiki_key")] pub wiki_key:String,
    /// Choose a server by region before launch. "Auto" uses the nearest one.
    #[serde(default)] pub matchmaking:bool,
    #[serde(default="auto")] pub region:String
}
fn yes()->bool{true}
fn auto()->String{dl_core::matchmaking::AUTO.into()}
fn wiki_key()->String{"F8".into()}
impl Preferences {
    pub fn hotkey(&self)->Option<&str>{(self.wiki && self.wiki_key!="Off").then_some(self.wiki_key.as_str())}
}
impl Default for Preferences {
    fn default()->Self {Self{theme:"Dark".into(),accent:"#e0907a".into(),intensity:68,blur:16,
        opaque:false,motion:false,performance:false,auto_update:true,tray:false,close:false,
        remember:true,notifications:true,startup:false,record:false,collapsed:false,deepbind:false,dl_updates:true,seen:String::new(),wiki:false,wiki_key:wiki_key(),matchmaking:false,region:auto()}}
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
        ensure!(p.seen.len()<=24 && p.seen.bytes().all(|c|c.is_ascii_digit()||c==b'.'),"Invalid version record");
        ensure!(crate::hotkey::accepted(&p.wiki_key),"Unsupported wiki key");
        ensure!(dl_core::matchmaking::accepted(&p.region),"Unsupported region");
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

/// A portable copy of DL's settings: profiles, preferences, Deepbind and other programs.
/// The dedicated Player location and allowlist records stay with each PC.
pub const BACKUP:&str="dl-settings-1";
#[derive(Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    pub format:String,pub version:String,pub library:Library,pub settings:Preferences,
    pub deepbind:Option<PathBuf>,pub programs:Vec<Program>,
    /// Saved builds. Missing in files from DL 0.1.7 and earlier.
    #[serde(default,skip_serializing_if="Option::is_none")] pub notebook:Option<crate::notebook::Notebook>
}

impl Backup {
    pub fn of(config:&Config)->Self{
        Self{format:BACKUP.into(),version:dl_core::VERSION.into(),library:config.library.clone(),settings:config.settings.clone(),deepbind:config.deepbind.clone(),programs:config.programs.clone(),notebook:None}
    }

    /// Apply to a copy of the current configuration. Program paths that do not pass the same
    /// checks as the native dialog on this PC are dropped. Returns how many were dropped.
    pub fn apply(self,config:&mut Config)->Result<usize>{
        ensure!(self.format==BACKUP,"This is not a DL settings file");
        self.library.validate()?;
        let mut dropped=0;
        config.deepbind=self.deepbind.filter(|p|{let ok=crate::companion::accepted(p).is_ok();if !ok{dropped+=1}ok});
        let mut programs:Vec<Program>=Vec::new();
        for p in self.programs.into_iter().take(crate::companion::PROGRAM_LIMIT){
            if crate::companion::accepted_program(&p.path).is_ok() && !programs.iter().any(|q|q.path==p.path){programs.push(p)}else{dropped+=1}
        }
        config.programs=programs;
        config.library=self.library;
        let seen=std::mem::take(&mut config.settings.seen);
        config.settings=self.settings;
        config.settings.seen=seen;
        if config.deepbind.is_none(){config.settings.deepbind=false}
        config.migrate();
        config.validate()?;
        Ok(dropped)
    }
}
