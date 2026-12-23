use crate::{storage::*,version::Version,integrity};
use anyhow::{Context,Result,ensure};
use serde::{Deserialize,Serialize};
use std::{collections::BTreeMap,fs,path::{Path,PathBuf},sync::atomic::{AtomicBool,Ordering}};

pub const PLAYER:&str="RobloxPlayerBeta.exe";
const MARK:&str=".dl-owned-v1";
const OWNER:&[u8]=b"DL dedicated Roblox Player v1\n";
#[derive(Clone,Debug)]
pub struct Installation {root:PathBuf}
#[derive(Serialize,Deserialize,Debug)]
pub struct Receipt {pub build:Version,pub files:BTreeMap<String,String>}

pub fn check_cancel(cancel:&AtomicBool)->Result<()> {ensure!(!cancel.load(Ordering::Acquire),"Installation cancelled");Ok(())}
impl Installation {
    pub fn path(&self)->&Path { &self.root }
    pub fn is_owned(&self)->bool { self.owned().is_ok() }
    pub fn location(home:&Path,custom:Option<&Path>)->Result<Self>{
        let root=if let Some(parent)=custom{
            safe(parent)?;ensure!(parent.is_dir(),"Choose an existing folder on a local disk");
            let real=parent.canonicalize()?;
            ensure!(real.to_string_lossy().as_bytes().get(5)==Some(&b':') && !strict_child(&real,&home.canonicalize()?), "Choose another local folder outside DL");
            parent.join("DL-Roblox")
        }else{home.join("Roblox")};
        Self::checked(root,&local()?.join("Roblox"))
    }
    pub(crate) fn checked(root:PathBuf,standard:&Path)->Result<Self>{
        safe(&root)?;
        let ancestor=root.ancestors().find(|p|p.exists()).context("Drive not available")?;
        let real=ancestor.canonicalize()?;
        let standard=standard.canonicalize().unwrap_or_else(|_|standard.into());
        ensure!(!strict_child(&root,&standard) && !strict_child(&real,&standard) && !strict_child(&standard,&root),"DL cannot use the standard Roblox directory");
        ensure!(matches!(root.file_name().and_then(|v|v.to_str()),Some("DL-Roblox"|"Roblox")),"Invalid dedicated folder");
        Ok(Self{root})
    }
    fn owned(&self)->Result<()>{
        safe(&self.root)?;
        ensure!(limited(&self.root.join(MARK),128).ok().as_deref()==Some(OWNER),"This folder is not managed by DL. Choose an empty location.");
        Ok(())
    }
    pub fn prepare(&self)->Result<()>{
        mkdir(&self.root)?;
        if self.root.read_dir()?.next().is_none(){atomic(&self.root.join(MARK),OWNER)?;}
        self.owned()?;
        mkdir(&self.root.join("Versions"))?;
        self.recover()
    }
    pub fn current(&self)->Result<Option<Version>>{
        if !self.root.try_exists()? {return Ok(None)}
        self.owned()?;
        let p=self.root.join("current.json");
        if !p.try_exists()?{return Ok(None)}
        let v:Version=read(&p).context("Corrupt installation record. Repair the dedicated Player.")?;
        v.validate()?; Ok(Some(v))
    }
    /// True when the files a launch needs are present. Verification checks their content.
    pub fn ready(&self,v:&Version)->bool{self.dir(v).is_ok_and(|dir|dir.join(PLAYER).is_file() && dir.join(".dl-files.json").is_file())}
    /// The current production build.
    pub fn latest(&self,_cancel:&AtomicBool)->Result<Version>{crate::version::latest()}
    pub fn dir(&self,v:&Version)->Result<PathBuf>{v.validate()?;let p=self.root.join("Versions").join(&v.id);safe(&p)?;Ok(p)}
    pub fn stage(&self)->Result<PathBuf>{
        self.prepare()?;let p=self.root.join(".staging");clear_tree(&p)?;mkdir(&p)?;Ok(p)
    }
    // A replacement may be interrupted between the two directory renames.
    pub fn recover(&self)->Result<()>{
        self.owned()?;
        let journal=self.root.join("transaction.json");
        if journal.try_exists()?{
            let v:Version=read(&journal)?;
            let target=self.dir(&v)?;
            let old=self.root.join(".previous");safe(&old)?;
            if old.exists()&&!target.exists(){fs::rename(&old,&target)?;}
            if target.try_exists()? && !self.root.join(".staging").try_exists()?{
                let r:Receipt=read(&target.join(".dl-files.json"))?;
                ensure!(r.build==v && r.files.contains_key(PLAYER) && target.join(PLAYER).is_file(),"Interrupted deployment needs repair");
                write(&self.root.join("current.json"),&v)?;
            }
            clear_tree(&old)?;fs::remove_file(journal)?;
        }
        Ok(())
    }
    pub fn commit(&self,v:&Version)->Result<()>{
        self.owned()?;let stage=self.root.join(".staging");safe(&stage)?;
        let r:Receipt=read(&stage.join(".dl-files.json"))?;
        ensure!(r.build==*v&&r.files.contains_key(PLAYER)&&stage.join(PLAYER).is_file(),"Incomplete installation");
        let target=self.dir(v)?;let old=self.root.join(".previous");
        let prior=self.current().ok().flatten();
        let journal=self.root.join("transaction.json");write(&journal,v)?;
        if target.try_exists()?{fs::rename(&target,&old)?;}
        if let Err(e)=fs::rename(&stage,&target){self.recover()?;return Err(e.into())}
        write(&self.root.join("current.json"),v)?;
        clear_tree(&old)?;fs::remove_file(journal)?;
        if let Some(prior)=prior.filter(|p|p.id!=v.id){
            let path=self.dir(&prior)?;
            if path.join(".dl-files.json").is_file(){clear_tree(&path)?;}
        }
        Ok(())
    }
    pub fn verify(&self,v:&Version,cancel:&AtomicBool)->Result<()> {
        self.owned()?;
        let path=self.dir(v)?;
        let receipt:Receipt=read(&path.join(".dl-files.json")).context("Missing file inventory. Repair the dedicated Player.")?;
        ensure!(receipt.build==*v&&receipt.files.contains_key(PLAYER),"File inventory does not match the deployment");
        let actual=integrity::inventory(&path,cancel)?;
        ensure!(actual==receipt.files,"Files changed or are missing. Repair the dedicated Player.");
        integrity::publisher(&path.join(PLAYER))
    }
    /// Folders that a launch never reads: an abandoned staging tree, a leftover swap folder
    /// and complete older builds. Empty while a replacement journal awaits recovery.
    pub fn leftovers(&self)->Result<Vec<PathBuf>>{
        if !self.root.try_exists()? {return Ok(vec![])}
        self.owned()?;
        if self.root.join("transaction.json").try_exists()? {return Ok(vec![])}
        let current=self.current()?.map(|v|v.id);
        let mut out=vec![];
        for n in [".staging",".previous"]{let p=self.root.join(n);safe(&p)?;if p.is_dir(){out.push(p)}}
        let versions=self.root.join("Versions");
        if versions.is_dir(){
            for entry in versions.read_dir()?{
                let path=entry?.path();
                let Some(name)=path.file_name().and_then(|n|n.to_str()) else {continue};
                let hex=name.strip_prefix("version-").unwrap_or("");
                if current.as_deref()==Some(name) || hex.len()!=16 || !hex.bytes().all(|c|c.is_ascii_hexdigit()) {continue}
                safe(&path)?;
                if fs::symlink_metadata(&path)?.is_dir(){out.push(path)}
            }
        }
        Ok(out)
    }
    pub fn remove(&self)->Result<()>{
        self.owned()?;
        // Never delete a parent selected by a user, an unmarked root or an unrelated sibling.
        for n in ["Versions",".staging",".previous","current.json","transaction.json",MARK]{safe(&self.root.join(n))?;}
        for n in ["Versions",".staging",".previous"]{clear_tree(&self.root.join(n))?;}
        for n in ["current.json","transaction.json",MARK]{let p=self.root.join(n);safe(&p)?;if p.try_exists()?{fs::remove_file(p)?;}}
        if self.root.read_dir()?.next().is_none(){fs::remove_dir(&self.root)?;}
        Ok(())
    }
}
