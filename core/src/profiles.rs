use serde::{Deserialize,Serialize};
use std::collections::BTreeSet;
use crate::flags::{self,Flags};
use anyhow::{Result,ensure,Context};

#[derive(Serialize,Deserialize,Clone,Debug,PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Profile{pub name:String,pub flags:Flags}
impl Profile{
    pub fn validate(&self)->Result<()>{
        ensure!(!self.name.trim().is_empty() && self.name.trim()==self.name && self.name.chars().count()<=40 && !self.name.chars().any(|c|c.is_control()) && !self.name.starts_with(['=','+','-','@']),"Enter a valid profile name of 1–40 characters");
        flags::validate(&self.flags)
    }
}
pub fn builtins()->Vec<Profile>{
    [("Default",None,None),("Competitive",Some(2),Some(1)),("Balanced",Some(2),Some(2)),("Maximum FPS",Some(0),Some(1)),("Low-End PC",Some(0),None),("Visual Quality",Some(3),Some(4)),("Custom",None,None)].into_iter().map(|(name,tex,aa)|{
        let mut flags=Flags::new();
        if let Some(t)=tex{
            flags.insert("DFFlagTextureQualityOverrideEnabled".into(),"True".into());
            flags.insert("DFIntTextureQualityOverride".into(),t.to_string());
        }
        if let Some(a)=aa{flags.insert("FIntDebugForceMSAASamples".into(),a.to_string());}
        Profile{name:name.into(),flags}
    }).collect()
}
#[derive(Serialize,Deserialize,Clone)]
#[serde(deny_unknown_fields)]
pub struct Library {pub active:String,pub default:String,pub profiles:Vec<Profile>}
impl Default for Library{
    fn default()->Self{Self{active:"Default".into(),default:"Default".into(),profiles:builtins()}}
}
impl Library{
    pub fn selected(&self)->Result<&Profile>{self.profiles.iter().find(|p|p.name==self.active).context("Choose an existing launch profile")}
    pub fn validate(&self)->Result<()>{
        let base=builtins();
        ensure!((base.len()..=100).contains(&self.profiles.len()),"A library supports up to 100 profiles");
        let mut used=BTreeSet::new();
        for (i,p) in self.profiles.iter().enumerate(){
            p.validate()?;
            if let Some(b)=base.get(i){ensure!(p.name==b.name && (i!=0||p.flags.is_empty()),"Built-in names and the Default configuration are protected");}
            ensure!(used.insert(p.name.to_lowercase()),"Profile names must be unique");
        }
        self.selected()?;ensure!(self.profiles.iter().any(|p|p.name==self.default),"Select a valid default profile");Ok(())
    }
}
pub fn import(raw:&str)->Result<Profile>{
    ensure!(raw.len()<=64*1024,"Profile exceeds 64 KiB");
    let p=if let Ok(p)=serde_json::from_str::<Profile>(raw){p}else{
        Profile{name:"Imported".into(),flags:serde_json::from_str(raw).context("Use DL profile JSON or a flat object with string values")?}
    };
    p.validate()?;Ok(p)
}
