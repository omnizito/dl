//! A private Sober installation. Roblox has no Linux Player and blocks its Windows Player under
//! Wine, so DL runs the Sober Flatpak. Everything lives below one marked folder:
//! `flatpak/` is a Flatpak installation of its own, `home/` is the home folder Sober sees.
//! The user's Flatpak installations, their Sober and its sign-in, link handlers and menu
//! entries are never changed.
use crate::{host,storage::*,version::{self,Version}};
use anyhow::{Context,Result,bail,ensure};
use std::{borrow::Cow,ffi::OsStr,fs,io::{BufRead,BufReader,ErrorKind,Read},os::unix::fs::PermissionsExt,path::{Path,PathBuf},process::{Command,Stdio},sync::atomic::{AtomicBool,Ordering},time::Duration};

pub const APP:&str="org.vinegarhq.Sober";
pub(crate) const REFERENCE:&str="app/org.vinegarhq.Sober/x86_64/stable";
pub(crate) const REMOTE:&str="flathub";
const URL:&str="https://dl.flathub.org/repo/";
/// Flathub's public signing key. Builds that it did not sign are rejected by Flatpak.
const KEY:&[u8]=include_bytes!("flathub.gpg");
const MARK:&str=".dl-owned-v1";
const OWNER:&[u8]=b"DL dedicated Sober v1\n";

#[derive(Clone,Debug)]
pub struct Installation{root:PathBuf,url:Cow<'static,str>,key:Cow<'static,[u8]>}

pub fn check_cancel(cancel:&AtomicBool)->Result<()>{ensure!(!cancel.load(Ordering::Acquire),"Installation cancelled");Ok(())}

impl Installation{
    pub fn path(&self)->&Path{&self.root}
    pub fn is_owned(&self)->bool{self.owned().is_ok()}
    pub fn location(home:&Path,custom:Option<&Path>)->Result<Self>{
        let root=if let Some(parent)=custom{
            safe(parent)?;ensure!(parent.is_dir(),"Choose an existing folder on a local disk");
            ensure!(!strict_child(&parent.canonicalize()?,&home.canonicalize()?),"Choose another local folder outside DL");
            parent.join("DL-Roblox")
        }else{home.join("Roblox")};
        let mut shared=vec![PathBuf::from("/var/lib/flatpak"),local()?.join("flatpak")];
        if let Ok(user)=user(){shared.push(resolve(&user.join(".var/app"))?);}
        Self::checked(root,&shared)
    }
    pub(crate) fn checked(root:PathBuf,shared:&[PathBuf])->Result<Self>{
        safe(&root)?;
        ensure!(!shared.iter().any(|s|strict_child(&root,s)||strict_child(s,&root)),"DL cannot use a shared Flatpak directory");
        ensure!(matches!(root.file_name().and_then(|v|v.to_str()),Some("DL-Roblox"|"Roblox")),"Invalid dedicated folder");
        Ok(Self{root,url:URL.into(),key:KEY.into()})
    }
    /// Tests use a disposable repository with its own key.
    #[cfg(test)]
    pub(crate) fn with_remote(mut self,url:String,key:Vec<u8>)->Self{self.url=url.into();self.key=key.into();self}

    fn owned(&self)->Result<()>{
        safe(&self.root)?;
        ensure!(limited(&self.root.join(MARK),128).ok().as_deref()==Some(OWNER),"This folder is not managed by DL. Choose an empty location.");
        Ok(())
    }
    /// The home folder Sober sees. It holds its settings, sign-in and Roblox download.
    pub(crate) fn home(&self)->PathBuf{self.root.join("home")}
    pub(crate) fn config(&self)->PathBuf{self.home().join(".var/app").join(APP).join("config/sober/config.json")}
    fn repository(&self)->PathBuf{self.root.join("flatpak")}

    /// A flatpak command that can only change the private installation.
    pub(crate) fn flatpak(&self)->Command{
        let mut command=host::command("flatpak");
        command.env("FLATPAK_USER_DIR",self.repository());
        command
    }
    /// Run a flatpak management command and return its output. Cancelling stops it. OSTree
    /// keeps the previous build until a new one is complete.
    pub(crate) fn run<S:AsRef<OsStr>>(&self,args:impl IntoIterator<Item=S>,cancel:&AtomicBool,line:&mut dyn FnMut(&str))->Result<String>{
        check_cancel(cancel)?;
        let mut child=self.flatpak().env("LC_ALL","C").args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(missing)?;
        let (send,lines)=std::sync::mpsc::channel::<(bool,String)>();
        let read=|from:Box<dyn Read+Send>,error:bool|{
            let send=send.clone();
            std::thread::spawn(move||for line in BufReader::new(from).split(b'\n').map_while(|l|l.ok()){
                if send.send((error,String::from_utf8_lossy(&line).into_owned())).is_err(){break}
            })
        };
        read(Box::new(child.stdout.take().context("flatpak output is unavailable")?),false);
        read(Box::new(child.stderr.take().context("flatpak output is unavailable")?),true);
        drop(send);
        let (mut output,mut errors)=(String::new(),String::new());
        loop{
            match lines.recv_timeout(Duration::from_millis(150)){
                Ok((error,text))=>{
                    line(&text);
                    let target=if error{&mut errors}else{&mut output};
                    if target.len()+text.len()<4*1024*1024{target.push_str(&text);target.push('\n')}
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected)=>break,
                Err(_)=>()
            }
            if cancel.load(Ordering::Acquire){let _=child.kill();let _=child.wait();bail!("Installation cancelled")}
        }
        let status=child.wait()?;
        if !status.success(){
            let reason=errors.lines().rev().find(|l|!l.trim().is_empty()).unwrap_or("no details").trim().trim_start_matches("error: ").to_owned();
            bail!("Flatpak reported a problem: {reason}")
        }
        Ok(output+&errors)
    }

    pub fn prepare(&self)->Result<()>{
        ensure!(cfg!(target_arch="x86_64"),"Sober is only published for x86-64 computers");
        mkdir(&self.root)?;
        if self.root.read_dir()?.next().is_none(){atomic(&self.root.join(MARK),OWNER)?;}
        self.owned()?;
        // Sign-in data ends up below this folder.
        fs::set_permissions(&self.root,fs::Permissions::from_mode(0o700))?;
        mkdir(&self.repository())?;mkdir(&self.home())?;
        if self.remote().is_err(){
            let quiet=&AtomicBool::new(false);
            let key=self.root.join("flathub.gpg");
            atomic(&key,&self.key)?;
            let import=format!("--gpg-import={}",key.display());
            // An existing source is corrected in place, because deleting it forgets what it installed.
            let known=self.repository().join("repo/config").is_file() && self.run(["remotes","--user","--columns=name"],quiet,&mut |_|())?.lines().any(|l|l.trim()==REMOTE);
            if known{
                let keys=self.repository().join("repo/flathub.trustedkeys.gpg");
                safe(&keys)?;
                if keys.try_exists()?{fs::remove_file(&keys)?;}
                let url=format!("--url={}",self.url);
                self.run(["remote-modify","--user","--gpg-verify",&import,&url,REMOTE],quiet,&mut |_|())
            }else{self.run(["remote-add","--user",&import,REMOTE,&self.url],quiet,&mut |_|())}.context("Could not add the Flathub source")?;
            fs::remove_file(&key)?;
        }
        self.remote()
    }
    /// Flathub must be the only source, with signature checks on.
    fn remote(&self)->Result<()>{
        let text=String::from_utf8(limited(&self.repository().join("repo/config"),64*1024)?)?;
        let mut section="";
        let (mut remotes,mut url,mut signed,mut summary)=(0,false,false,false);
        for line in text.lines().map(str::trim){
            if line.starts_with('['){section=line;if line.starts_with("[remote "){remotes+=1}continue}
            if section!=format!("[remote \"{REMOTE}\"]"){continue}
            match line.split_once('=').map(|(k,v)|(k.trim(),v.trim())){
                Some(("url",v))=>url=v.trim_end_matches('/')==self.url.trim_end_matches('/'),
                Some(("gpg-verify",v))=>signed=v=="true",
                Some(("gpg-verify-summary",v))=>summary=v=="true",
                _=>()
            }
        }
        ensure!(remotes==1 && url && signed && summary,"The Flathub source of the dedicated Player changed. Repair the dedicated Player.");
        Ok(())
    }
    /// The current build on Flathub.
    pub fn latest(&self,cancel:&AtomicBool)->Result<Version>{
        self.owned()?;self.remote()?;
        version::parse(&self.run(["remote-info","--user",REMOTE,REFERENCE],cancel,&mut |_|())?)
    }
    /// The build Flatpak has deployed in the private installation.
    pub(crate) fn deployed(&self,cancel:&AtomicBool)->Result<Version>{
        let text=self.run(["info","--user",REFERENCE],cancel,&mut |_|())?;
        ensure!(version::field(&text,"Origin")==Some(REMOTE),"The dedicated Sober did not come from Flathub. Repair the dedicated Player.");
        version::parse(&text)
    }
    pub fn current(&self)->Result<Option<Version>>{
        if !self.root.try_exists()?{return Ok(None)}
        self.owned()?;
        let p=self.root.join("current.json");
        if !p.try_exists()?{return Ok(None)}
        let v:Version=read(&p).context("Corrupt installation record. Repair the dedicated Player.")?;
        v.validate()?;Ok(Some(v))
    }
    pub(crate) fn commit(&self,v:&Version)->Result<()>{self.owned()?;v.validate()?;write(&self.root.join("current.json"),v)}
    /// True when the files a launch needs are present. Verification checks their content.
    pub fn ready(&self,v:&Version)->bool{
        v.validate().is_ok() && self.repository().join(REFERENCE).join(&v.id).join("files/bin/sober").is_file()
    }
    /// Flatpak finishes or discards an interrupted change by itself.
    pub fn recover(&self)->Result<()>{self.owned()}
    pub fn verify(&self,v:&Version,cancel:&AtomicBool)->Result<()>{
        self.owned()?;self.remote()?;
        ensure!(self.ready(v) && self.deployed(cancel)?.id==v.id,"The installed Sober does not match its record. Repair the dedicated Player.");
        // Checks every installed file against the signed commit. It exits with 0 either way.
        let report=self.run(["repair","--user","--dry-run"],cancel,&mut |_|())?;
        ensure!(intact(&report),"Files changed or are missing. Repair the dedicated Player.");
        Ok(())
    }
    /// Flatpak removes replaced builds itself.
    pub fn leftovers(&self)->Result<Vec<PathBuf>>{Ok(vec![])}
    pub fn remove(&self)->Result<()>{
        self.owned()?;
        // Never delete a parent selected by a user, an unmarked root or an unrelated sibling.
        for n in ["flatpak","home","current.json","flathub.gpg",MARK]{safe(&self.root.join(n))?;}
        for n in ["flatpak","home"]{clear_tree(&self.root.join(n))?;}
        for n in ["current.json","flathub.gpg",MARK]{let p=self.root.join(n);if p.try_exists()?{fs::remove_file(p)?;}}
        if self.root.read_dir()?.next().is_none(){fs::remove_dir(&self.root)?;}
        Ok(())
    }
}
/// Reads a `flatpak repair --dry-run` report.
fn intact(report:&str)->bool{
    report.contains(REFERENCE) && !report.lines().any(|l|l.contains("Dry run:") || l.contains("invalid") || l.contains("missing") || l.contains("Corrupted") || l.contains("partial"))
}
pub(crate) fn missing(e:std::io::Error)->anyhow::Error{
    if e.kind()==ErrorKind::NotFound{anyhow::anyhow!("Flatpak is not installed. Install the flatpak package of your distribution, then try again.")}
    else{anyhow::Error::from(e).context("Flatpak could not be started")}
}

#[test]
fn the_flathub_key_is_the_published_one(){
    // Fingerprint 6E5C 05D9 79C7 6DAF 93C0 8135 4184 DD4D 907A 7CAE. This copy expires on 2027-06-14.
    use sha2::{Digest,Sha256};
    let hash:String=Sha256::digest(KEY).iter().map(|b|format!("{b:02x}")).collect();
    assert_eq!(hash,"8bdc20abc4e19c0796460beb5bfe0e7aa4138716999e19c6f2dbdd78cc41aeaa");
}
#[test]
fn repair_reports_are_read_strictly(){
    let good="Working on the user installation at /x\n[2/2] Verifying flathub:app/org.vinegarhq.Sober/x86_64/stable…\nChecking remotes...\n";
    assert!(intact(good));
    assert!(!intact("Checking remotes...\n"));
    assert!(!intact(&(good.to_owned()+"Object invalid: 00.file\n")));
    assert!(!intact(&(good.to_owned()+"Dry run: Deleting ref flathub:app/org.vinegarhq.Sober/x86_64/stable due to missing objects\n")));
}
