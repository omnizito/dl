use anyhow::{Result,ensure};
use serde::{Serialize,Deserialize};

/// One published Sober build. The id is its full OSTree commit, which Flathub signs.
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version{pub id:String,pub version:String}
impl Version{
    pub fn validate(&self)->Result<()>{
        ensure!(self.id.len()==64 && self.id.bytes().all(|c|c.is_ascii_hexdigit()) && plain(&self.version),"Invalid Sober version record");
        Ok(())
    }
}
/// The version format kept in the installation record and in recorded sessions.
pub fn plain(v:&str)->bool{!v.is_empty() && v.len()<=40 && v.bytes().all(|c|c.is_ascii_alphanumeric() || matches!(c,b'.'|b'-'|b'_'|b'+'))}

/// Read the labelled lines of `flatpak info` and `flatpak remote-info`.
pub(crate) fn field<'a>(text:&'a str,name:&str)->Option<&'a str>{
    text.lines().find_map(|line|{let (key,value)=line.split_once(':')?;(key.trim()==name).then_some(value.trim())}).filter(|v|!v.is_empty())
}
pub(crate) fn parse(text:&str)->Result<Version>{
    // `flatpak info` renames the label while a newer build is known.
    let id=field(text,"Commit").or_else(||field(text,"Active commit")).unwrap_or_default().to_ascii_lowercase();
    // Flathub lists Sober without a version. Show the build date and a short commit instead.
    let version=field(text,"Version").filter(|v|plain(v)).map_or_else(||{
        let date=field(text,"Date").and_then(|d|d.split_whitespace().next()).filter(|d|d.len()==10 && plain(d));
        date.map_or_else(||id.chars().take(12).collect(),|d|format!("{d}-{}",id.chars().take(7).collect::<String>()))
    },str::to_owned);
    let v=Version{id,version};
    v.validate()?;
    Ok(v)
}
