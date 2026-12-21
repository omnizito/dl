//! Builds typed by the user. Stored locally and never read from the game.
use anyhow::{Result,ensure};
use serde::{Deserialize,Serialize};
use std::collections::BTreeMap;

pub const ATTRIBUTES:[&str;16]=["Strength","Fortitude","Agility","Intelligence","Willpower","Charisma",
    "Heavy Weapon","Medium Weapon","Light Weapon",
    "Flamecharm","Frostdraw","Thundercall","Galebreathe","Shadowcast","Ironsing","Bloodrend"];

#[derive(Deserialize,Serialize,Clone,Default,Debug,PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Notebook {pub builds:Vec<Build>}
#[derive(Deserialize,Serialize,Clone,Default,Debug,PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Build {
    pub name:String,pub aspect:String,pub oath:String,pub weapon:String,pub armor:String,
    pub attributes:BTreeMap<String,u8>,pub mantras:Vec<String>,pub talents:Vec<String>,pub notes:String
}
fn line(text:&str,limit:usize,required:bool)->bool{
    (!required || !text.trim().is_empty()) && text.chars().count()<=limit && !text.chars().any(char::is_control)
}
impl Notebook {
    pub fn validate(&self)->Result<()>{
        ensure!(self.builds.len()<=100,"Up to 100 builds");
        for b in &self.builds{
            ensure!(line(&b.name,60,true),"Give the build a name of up to 60 characters");
            ensure!([&b.aspect,&b.oath,&b.weapon,&b.armor].iter().all(|t|line(t,80,false)),"Build details can have up to 80 characters");
            ensure!(b.attributes.iter().all(|(k,v)|ATTRIBUTES.contains(&k.as_str()) && *v<=100),"Attributes go from 0 to 100");
            ensure!(b.mantras.len()<=60 && b.talents.len()<=200,"Too many mantras or talents in one build");
            ensure!(b.mantras.iter().chain(&b.talents).all(|t|line(t,80,true)),"Mantra and talent names can have up to 80 characters");
            ensure!(b.notes.chars().count()<=4000 && !b.notes.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\r'|'\t')),"Build notes can have up to 4000 characters");
        }
        Ok(())
    }
}

#[test]
fn notebook_limits_are_enforced(){
    let build=Build{name:"Frost".into(),attributes:[("Frostdraw".to_string(),100u8)].into(),notes:"a\nb".into(),..Default::default()};
    let ok=Notebook{builds:vec![build.clone()]};
    assert!(ok.validate().is_ok());
    let with=|change:fn(&mut Build)|{let mut n=ok.clone();change(&mut n.builds[0]);n.validate()};
    assert!(with(|b|b.name=" ".into()).is_err());
    assert!(with(|b|b.weapon="a\nb".into()).is_err());
    assert!(with(|b|{b.attributes.insert("Luck".into(),1);}).is_err());
    assert!(with(|b|{b.attributes.insert("Agility".into(),101);}).is_err());
    assert!(with(|b|b.mantras=vec!["".into()]).is_err());
    assert!(serde_json::from_str::<Notebook>(r#"{"builds":[],"path":"C:/"}"#).is_err());
}
