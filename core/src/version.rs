use anyhow::{ensure,Result,Context,bail};
use serde::{Serialize,Deserialize};
use crate::network::{self,Host};

#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct Version {#[serde(rename="clientVersionUpload")]pub id:String,pub version:String}
impl Version{
    pub fn validate(&self)->Result<()>{
        let hex=self.id.strip_prefix("version-").unwrap_or("");
        ensure!(hex.len()==16 && hex.bytes().all(|c|c.is_ascii_hexdigit()) && self.version.split('.').count()==4 && self.version.split('.').all(|s|s.parse::<u32>().is_ok()),"Invalid WindowsPlayer version record");Ok(())
    }
}
/// The version format kept in recorded sessions.
pub fn plain(v:&str)->bool{v.split('.').count()==4 && v.split('.').all(|v|v.parse::<u32>().is_ok() && !v.starts_with('+'))}
pub fn latest()->Result<Version>{
    let bytes=network::small(Host::Version,"/v2/client-version/WindowsPlayer")?;
    let v:Version=serde_json::from_slice(&bytes)?;v.validate()?;Ok(v)
}
#[derive(Debug,Clone)]
pub struct Package{pub name:String,pub hash:String,pub size:u64,pub expanded:u64,pub folder:&'static str}
pub fn manifest(text:&str)->Result<Vec<Package>>{
    let mut lines=text.trim().lines().map(str::trim);
    ensure!(lines.next()==Some("v0"),"Unsupported deployment manifest format");
    let mut out:Vec<Package>=vec![];
    while let Some(name)=lines.next(){
        let mut next=||lines.next().context("Truncated manifest");
        let hash=next()?.to_ascii_lowercase();let size:u64=next()?.parse()?;let expanded:u64=next()?.parse()?;
        ensure!(hash.len()==32 && hash.bytes().all(|b|b.is_ascii_hexdigit()) && size>0 && size<1024*1024*1024 && expanded<2_000_000_000,"Invalid package metadata");
        let folder=match name{
            "RobloxPlayerInstaller.exe"=>continue,
            "RobloxApp.zip"|"Libraries.zip"|"redist.zip"|"WebView2.zip"=>"",
            "WebView2RuntimeInstaller.zip"=>"WebView2RuntimeInstaller",
            "shaders.zip"=>"shaders","ssl.zip"=>"ssl",
            "content-avatar.zip"=>"content/avatar","content-configs.zip"=>"content/configs",
            "content-fonts.zip"=>"content/fonts","content-sky.zip"=>"content/sky",
            "content-sounds.zip"=>"content/sounds","content-models.zip"=>"content/models",
            "content-textures2.zip"=>"content/textures","content-textures3.zip"=>"PlatformContent/pc/textures",
            "content-terrain.zip"=>"PlatformContent/pc/terrain",
            "content-platform-fonts.zip"=>"PlatformContent/pc/fonts",
            "content-platform-dictionaries.zip"=>"PlatformContent/pc/shared_compression_dictionaries",
            "extracontent-luapackages.zip"=>"ExtraContent/LuaPackages",
            "extracontent-translations.zip"=>"ExtraContent/translations",
            "extracontent-models.zip"=>"ExtraContent/models",
            "extracontent-textures.zip"=>"ExtraContent/textures",
            "extracontent-places.zip"=>"ExtraContent/places",
            _=>bail!("Roblox changed the package list. Update DL before installing.")
        };
        ensure!(!out.iter().any(|p|p.name==name),"Duplicate package");
        out.push(Package{name:name.into(),hash,size,expanded,folder});
    }
    for required in ["RobloxApp.zip","shaders.zip","content-configs.zip","ssl.zip","content-fonts.zip","extracontent-luapackages.zip"]{
        ensure!(out.iter().any(|p|p.name==required),"Incomplete Roblox manifest");
    }
    ensure!(out.iter().map(|p|p.expanded).sum::<u64>()<4_000_000_000,"Unexpected deployment size");Ok(out)
}
pub fn packages(v:&Version)->Result<Vec<Package>>{
    v.validate()?;
    manifest(std::str::from_utf8(&network::small(Host::Packages,&format!("/{}-rbxPkgManifest.txt",v.id))?)?)
}
