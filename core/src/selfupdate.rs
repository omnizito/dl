//! DL's own updates from the project's GitHub releases. The repository, API host and asset
//! hosts are fixed here. Nothing about the source comes through IPC. Release files are
//! unsigned, so the SHA-256 from the same release proves an intact download, not a publisher.
use anyhow::{Context,Result,bail,ensure};
use serde::{Deserialize,Serialize};
use serde_json::Value;
use std::{fs,path::{Path,PathBuf},sync::atomic::AtomicBool};
use crate::{install::check_cancel,integrity::digest,network::{self,Host},storage};

const LATEST:&str="/repos/omnizito/dl/releases/latest";
const ASSET:&str="Accept: application/octet-stream\r\nX-GitHub-Api-Version: 2022-11-28\r\n";
const JSON:&str="Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n";
const LIMIT:u64=64*1024*1024;

#[derive(Serialize,Deserialize,Clone,Debug,PartialEq)]
pub struct Release{pub version:String,pub page:String,setup:Asset,sums:Asset}
#[derive(Serialize,Deserialize,Clone,Debug,PartialEq)]
struct Asset{id:u64,name:String,size:u64}

/// Parse a plain MAJOR.MINOR.PATCH version.
pub fn parse(v:&str)->Option<(u64,u64,u64)>{
    let mut parts=v.split('.').map(|p|p.parse::<u64>().ok().filter(|n|n.to_string()==p));
    let out=(parts.next()??,parts.next()??,parts.next()??);
    parts.next().is_none().then_some(out)
}
pub fn newer(candidate:&str,current:&str)->bool{
    matches!((parse(candidate),parse(current)),(Some(a),Some(b)) if a>b)
}

pub fn latest()->Result<Release>{
    let mut bytes=Vec::new();
    network::stream_with(Host::GitHub,LATEST,JSON,|chunk|{ensure!(bytes.len()+chunk.len()<=2_000_000,"Unexpected response size");bytes.extend_from_slice(chunk);Ok(())})
        .context("Could not reach the DL releases on GitHub")?;
    from_json(&serde_json::from_slice(&bytes)?)
}

fn from_json(json:&Value)->Result<Release>{
    let tag=json["tag_name"].as_str().context("The latest release has no version")?;
    let version=tag.strip_prefix('v').filter(|v|parse(v).is_some()).context("Unrecognized release version")?.to_owned();
    ensure!(json["draft"]==false && json["prerelease"]==false,"The latest release is not final");
    let find=|name:&str|->Result<Asset>{
        let a=json["assets"].as_array().into_iter().flatten().find(|a|a["name"]==name).with_context(||format!("The release is missing {name}"))?;
        let size=a["size"].as_u64().context("Invalid asset size")?;
        ensure!(size>0 && size<=LIMIT,"Unexpected size for {name}");
        Ok(Asset{id:a["id"].as_u64().context("Invalid asset")?,name:name.to_owned(),size})
    };
    Ok(Release{setup:find(&format!("DL_{version}_x64-setup.exe"))?,sums:find("SHA256SUMS.txt")?,
        page:format!("https://github.com/omnizito/dl/releases/tag/{tag}"),version})
}

fn fetch(asset:&Asset,mut consume:impl FnMut(&[u8])->Result<()>)->Result<()>{
    let url=network::location(Host::GitHub,&format!("/repos/omnizito/dl/releases/assets/{}",asset.id),ASSET)?;
    let (host,path)=Host::asset_location(&url)?;
    network::stream(host,&path,|chunk|consume(chunk))
}

/// Download the installer into `dir`, check its size and SHA-256, and return its path.
pub fn download(release:&Release,dir:&Path,cancel:&AtomicBool,mut progress:impl FnMut(u64,u64))->Result<PathBuf>{
    let mut sums=Vec::new();
    fetch(&release.sums,|c|{ensure!(sums.len()+c.len()<=64*1024,"Unexpected checksum file");sums.extend_from_slice(c);Ok(())})?;
    let expected=expected_hash(&String::from_utf8(sums)?,&release.setup.name)?;
    storage::mkdir(dir)?;
    let target=dir.join(&release.setup.name);
    let part=dir.join(format!("{}.part",release.setup.name));
    storage::safe(&target)?;storage::safe(&part)?;
    let mut file=fs::File::create(&part)?;
    let mut done=0u64;
    let result=fetch(&release.setup,|chunk|{
        check_cancel(cancel)?;
        done+=chunk.len() as u64;
        ensure!(done<=release.setup.size,"Download larger than expected");
        std::io::Write::write_all(&mut file,chunk)?;
        progress(done,release.setup.size);
        Ok(())
    }).and_then(|_|{
        file.sync_all()?;drop(file);
        ensure!(done==release.setup.size,"Incomplete download");
        ensure!(digest(&part,false,cancel)?==expected,"The downloaded installer does not match the published checksum");
        if target.try_exists()?{fs::remove_file(&target)?}
        fs::rename(&part,&target)?;
        Ok(())
    });
    if let Err(e)=result{let _=fs::remove_file(&part);return Err(e)}
    Ok(target)
}

fn expected_hash(sums:&str,name:&str)->Result<String>{
    for line in sums.lines(){
        if let Some((hash,file))=line.trim().split_once("  ") && file==name {
            ensure!(hash.len()==64 && hash.bytes().all(|c|c.is_ascii_hexdigit()),"Invalid checksum");
            return Ok(hash.to_ascii_lowercase())
        }
    }
    bail!("The checksum list has no entry for {name}")
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn versions_and_release_parsing()->Result<()>{
        assert!(newer("0.1.10","0.1.2") && newer("1.0.0","0.9.9") && !newer("0.1.2","0.1.2") && !newer("0.1.1","0.1.2"));
        for bad in ["0.1","0.1.2.3","01.1.2","0.1.x","v0.1.2",""]{assert!(parse(bad).is_none(),"{bad}")}
        let asset=|id,name:&str|json!({"id":id,"name":name,"size":1000});
        let mut rel=json!({"tag_name":"v0.1.3","draft":false,"prerelease":false,"assets":[asset(1,"DL.exe"),asset(2,"DL_0.1.3_x64-setup.exe"),asset(3,"SHA256SUMS.txt")]});
        let r=from_json(&rel)?;
        assert_eq!((r.version.as_str(),r.setup.id,r.sums.id),("0.1.3",2,3));
        rel["tag_name"]=json!("v0.1.4");
        assert!(from_json(&rel).is_err(),"installer name must match the tag");
        rel["tag_name"]=json!("latest");
        assert!(from_json(&rel).is_err());
        let sums="aa  DL.exe\n".to_owned()+&"AB".repeat(32)+"  DL_0.1.3_x64-setup.exe\n";
        assert_eq!(expected_hash(&sums,"DL_0.1.3_x64-setup.exe")?,"ab".repeat(32));
        assert!(expected_hash(&sums,"DL.exe").is_err());
        assert!(Host::asset_location("https://release-assets.githubusercontent.com/x/y?sig=1").is_ok());
        for bad in ["http://release-assets.githubusercontent.com/x","https://evil.example/x","https://release-assets.githubusercontent.com.evil.example/x"]{
            assert!(Host::asset_location(bad).is_err(),"{bad}")
        }
        Ok(())
    }
}
