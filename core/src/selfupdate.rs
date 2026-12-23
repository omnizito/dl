//! DL's own updates from the project's GitHub releases. The repository, API host and asset
//! hosts are fixed here. Nothing about the source comes through IPC. Release files are
//! unsigned, so the SHA-256 from the same release proves an intact download, not a publisher.
use anyhow::{Context,Result,bail,ensure};
use serde::{Deserialize,Serialize};
use serde_json::Value;
use std::{fs,path::{Path,PathBuf},sync::atomic::AtomicBool};
use crate::{install::check_cancel,integrity::sha256,network::{self,Host}};

const LATEST:&str="/repos/omnizito/dl/releases/latest";
const ASSET:&str="Accept: application/octet-stream\r\nX-GitHub-Api-Version: 2022-11-28\r\n";
const JSON:&str="Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n";
// An AppImage carries its own copy of WebKitGTK.
const LIMIT:u64=if cfg!(windows){64}else{256}*1024*1024;

#[derive(Serialize,Deserialize,Clone,Debug,PartialEq)]
pub struct Release{pub version:String,pub page:String,setup:Option<Asset>,portable:Option<Asset>,sums:Asset}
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
    let names=files(&version);
    // Releases before Linux support have no AppImage. That is no reason to fail a check.
    let (setup,portable)=if cfg!(windows){(Some(find(&names.0)?),Some(find(&names.1)?))}else{(None,find(&names.1).ok())};
    Ok(Release{setup,portable,sums:find("SHA256SUMS.txt")?,
        page:format!("https://github.com/omnizito/dl/releases/tag/{tag}"),version})
}

/// Release file names for this platform: the installer and the self-contained program.
fn files(version:&str)->(String,String){
    if cfg!(windows){(format!("DL_{version}_x64-setup.exe"),"DL.exe".into())}else{(format!("DL_{version}_amd64.deb"),format!("DL_{version}_amd64.AppImage"))}
}

fn fetch(asset:&Asset,mut consume:impl FnMut(&[u8])->Result<()>)->Result<()>{
    let url=network::location(Host::GitHub,&format!("/repos/omnizito/dl/releases/assets/{}",asset.id),ASSET)?;
    let (host,path)=Host::asset_location(&url)?;
    network::stream(host,&path,|chunk|consume(chunk))
}

/// Which release file to fetch: the NSIS installer, or the portable executable.
#[derive(Clone,Copy,PartialEq,Debug)]
pub enum Kind{Installer,Portable}

/// Download one release file to `target`, check its size and SHA-256 against the release
/// checksum list, and only then move it into place. The caller checks that `target` is safe.
pub fn download(release:&Release,kind:Kind,target:&Path,cancel:&AtomicBool,mut progress:impl FnMut(u64,u64))->Result<()>{
    let asset=match kind{Kind::Installer=>&release.setup,Kind::Portable=>&release.portable}.as_ref().context("This release has no file for this system")?;
    let mut sums=Vec::new();
    fetch(&release.sums,|c|{ensure!(sums.len()+c.len()<=64*1024,"Unexpected checksum file");sums.extend_from_slice(c);Ok(())})?;
    let expected=expected_hash(&String::from_utf8(sums)?,&asset.name)?;
    let mut part=target.as_os_str().to_owned();part.push(".part");
    let part=PathBuf::from(part);
    let mut file=fs::File::create(&part).context("DL cannot write to this folder. Move DL to a folder you can write to, or use the installer.")?;
    let mut done=0u64;
    let result=fetch(asset,|chunk|{
        check_cancel(cancel)?;
        done+=chunk.len() as u64;
        ensure!(done<=asset.size,"Download larger than expected");
        std::io::Write::write_all(&mut file,chunk)?;
        progress(done,asset.size);
        Ok(())
    }).and_then(|_|{
        file.sync_all()?;drop(file);
        ensure!(done==asset.size,"Incomplete download");
        ensure!(sha256(&part,cancel)?==expected,"The downloaded file does not match the published checksum");
        if target.try_exists()?{fs::remove_file(target)?}
        fs::rename(&part,target)?;
        Ok(())
    });
    if let Err(e)=result{let _=fs::remove_file(&part);return Err(e)}
    Ok(())
}

/// The installer places uninstall.exe beside DL.exe. Without it, DL runs as the portable build.
pub fn is_portable(exe:&Path)->bool{
    !exe.parent().is_some_and(|dir|dir.join("uninstall.exe").is_file())
}

/// The previous executable kept after a portable update, removed on the next start.
pub fn previous(exe:&Path)->PathBuf{let mut p=exe.as_os_str().to_owned();p.push(".old");PathBuf::from(p)}

/// Swap a verified new executable into the running executable's place. Windows lets a running
/// program be renamed but not overwritten, so the current file moves to `<name>.old` first.
pub fn replace_running(exe:&Path,staged:&Path)->Result<()>{
    let old=previous(exe);
    if old.try_exists()?{fs::remove_file(&old).context("Close other copies of DL and try again")?}
    fs::rename(exe,&old).context("DL could not move its current executable aside")?;
    if let Err(e)=fs::rename(staged,exe){
        let _=fs::rename(&old,exe);
        return Err(anyhow::Error::from(e).context("DL could not put the new executable in place. The current version was kept."))
    }
    Ok(())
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
        let mut rel=json!({"tag_name":"v0.1.3","draft":false,"prerelease":false,"assets":[asset(1,"DL.exe"),asset(2,"DL_0.1.3_x64-setup.exe"),asset(3,"SHA256SUMS.txt"),asset(4,"DL_0.1.3_amd64.AppImage")]});
        let r=from_json(&rel)?;
        let id=|a:&Option<Asset>|a.as_ref().map(|a|a.id);
        assert_eq!((r.version.as_str(),id(&r.setup),id(&r.portable),r.sums.id),if cfg!(windows){("0.1.3",Some(2),Some(1),3)}else{("0.1.3",None,Some(4),3)});
        rel["tag_name"]=json!("v0.1.4");
        if cfg!(windows){assert!(from_json(&rel).is_err(),"installer name must match the tag")}
        else{assert_eq!(from_json(&rel)?.portable,None,"AppImage name must match the tag")}
        rel["tag_name"]=json!("latest");
        assert!(from_json(&rel).is_err());
        let sums="aa  DL.exe\n".to_owned()+&"AB".repeat(32)+"  DL_0.1.3_x64-setup.exe\n";
        assert_eq!(expected_hash(&sums,"DL_0.1.3_x64-setup.exe")?,"ab".repeat(32));
        assert!(expected_hash(&sums,"DL.exe").is_err());
        let dir=tempfile::tempdir()?;
        let exe=dir.path().join("DL.exe");
        let staged=dir.path().join(".DL-update.exe");
        fs::write(&exe,"old")?;fs::write(&staged,"new")?;
        assert!(is_portable(&exe));
        replace_running(&exe,&staged)?;
        assert_eq!((fs::read_to_string(&exe)?,fs::read_to_string(previous(&exe))?),("new".into(),"old".into()));
        assert!(!staged.exists());
        fs::write(dir.path().join("uninstall.exe"),"")?;
        assert!(!is_portable(&exe));
        assert!(Host::asset_location("https://release-assets.githubusercontent.com/x/y?sig=1").is_ok());
        for bad in ["http://release-assets.githubusercontent.com/x","https://evil.example/x","https://release-assets.githubusercontent.com.evil.example/x"]{
            assert!(Host::asset_location(bad).is_err(),"{bad}")
        }
        Ok(())
    }
}
