use std::{sync::OnceLock,collections::{BTreeMap,BTreeSet}};
use anyhow::{Result,ensure,Context};
use serde::Deserialize;
use serde_json::{json,Value};
use crate::network::{self,Host};

pub type Flags=BTreeMap<String,String>;
#[derive(Deserialize)]
pub struct Registry{pub items:Vec<Group>,pub sources:BTreeMap<String,String>}
#[derive(Deserialize)]
pub struct Group{pub key:String,pub category:String,pub label:String,pub ids:Vec<String>,pub options:Vec<OptionSet>,pub reason:String}
#[derive(Deserialize)]
pub struct OptionSet{pub values:Vec<String>}
pub const JSON:&str=include_str!("../registry.json");
pub fn registry()->&'static Registry{
    static DATA:OnceLock<Registry>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(JSON).expect("checked-in registry must parse"))
}
pub fn validate(flags:&Flags)->Result<()>{
    let mut recognized=0;
    for group in &registry().items{
        if !group.ids.iter().any(|id|flags.contains_key(id)){continue}
        ensure!(group.reason.is_empty(),"{} is unsupported. {}",group.key,group.reason);
        ensure!(group.options.iter().any(|op|op.values.len()==group.ids.len() && group.ids.iter().zip(&op.values).all(|(id,v)|flags.get(id)==Some(v))),"Incomplete or invalid {} override",group.key);
        recognized+=group.ids.len()
    }
    ensure!(recognized==flags.len(),"The configuration contains an unreviewed flag");
    ensure!(flags.keys().filter(|id|id.starts_with("FFlagDebugGraphicsPrefer")).count()<=1,"Renderer preferences conflict");
    Ok(())
}
pub fn requested_renderer(flags:&Flags)->&'static str{
    registry().items.iter()
        .filter(|group|group.category=="Rendering")
        .find(|group|group.ids.iter().any(|id|flags.get(id).is_some_and(|value|value=="True")))
        .map_or("Automatic",|group|group.label.as_str())
}
pub fn generate(flags:&Flags)->Result<Value>{validate(flags)?;Ok(json!(flags))}
pub fn check_live()->Result<BTreeSet<String>>{
    let json:Value=serde_json::from_slice(&network::small(Host::Forum,"/t/3966569/1.json")?)?;
    let post=json.pointer("/post_stream/posts/0/cooked").and_then(Value::as_str).context("The official allowlist could not be read")?;
    missing(post)
}
fn missing(post:&str)->Result<BTreeSet<String>>{
    let names:BTreeSet<_>=post.split(|c:char|!c.is_ascii_alphanumeric()).filter(|s|["FFlag","DFFlag","FInt","DFInt"].iter().any(|prefix|s.starts_with(prefix))).collect();
    ensure!(registry().items.iter().flat_map(|g|&g.ids).filter(|id|names.contains(id.as_str())).count()>=2,"Unrecognized allowlist format");
    Ok(registry().items.iter().flat_map(|g|&g.ids).filter(|id|!names.contains(id.as_str())).cloned().collect())
}
