//! The fixed HTTPS hosts. Each platform supplies its own transport.
#[cfg(windows)]
pub use crate::winhttp::{location,stream,stream_with};
#[cfg(target_os="linux")]
pub use crate::transport::{location,stream,stream_with};
use anyhow::{Result,ensure,Context};
#[derive(Clone,Copy)]
#[cfg_attr(target_os="linux",allow(dead_code))]
pub enum Host{Version,Packages,Forum,GitHub,ReleaseAssets,Objects,Wiki,Games,Regions,Location}
impl Host {
    pub(crate) fn name(self)->&'static str{match self{
        Self::Version=>"clientsettingscdn.roblox.com",Self::Packages=>"setup.rbxcdn.com",Self::Forum=>"devforum.roblox.com",
        Self::GitHub=>"api.github.com",Self::ReleaseAssets=>"release-assets.githubusercontent.com",Self::Objects=>"objects.githubusercontent.com",
        Self::Wiki=>"deepwoken.fandom.com",
        Self::Games=>"games.roblox.com",Self::Regions=>"apis.rovalra.com",Self::Location=>"ipinfo.io"
    }}
    /// GitHub serves release files from a signed URL on one of these hosts. No other redirect target is accepted.
    pub fn asset_location(url:&str)->Result<(Self,String)>{
        let rest=url.strip_prefix("https://").context("Unexpected download location")?;
        let (host,path)=rest.split_once('/').context("Unexpected download location")?;
        let host=[Self::ReleaseAssets,Self::Objects].into_iter().find(|h|h.name()==host).context("Unexpected download host")?;
        Ok((host,format!("/{path}")))
    }
}
pub fn small(host:Host,path:&str)->Result<Vec<u8>>{
    let mut bytes=Vec::new();
    stream(host,path,|chunk|{ensure!(bytes.len()+chunk.len()<=2_000_000,"Unexpected response size");bytes.extend_from_slice(chunk);Ok(())})?;
    Ok(bytes)
}
