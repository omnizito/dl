use crate::{archive,install::*,integrity::{digest,inventory,publisher},network::{self,Host},storage::*,version::{self,Version,Package}};
use anyhow::{ensure,Context,Result,bail};
use serde_json::{json,Value};
use std::{io::Write,fs::{self,File},path::{Path,PathBuf},time::Instant,sync::atomic::AtomicBool};
pub type Notify<'a>=&'a dyn Fn(Value);
pub fn state(emit:Notify,phase:&str){emit(json!({"phase":phase}))}
fn matches_package(p:&Path,pkg:&Package,cancel:&AtomicBool)->Result<bool>{
    safe(p)?;
    Ok(p.is_file()&&p.metadata()?.len()==pkg.size && digest(p,true,cancel)?==pkg.hash)
}
fn fetch(entry:&Package,v:&Version,target:&Path,cancel:&AtomicBool,mut progress:impl FnMut(u64))->Result<()>{
    let part=target.with_extension("part");
    safe(&part)?;
    if part.try_exists()?{fs::remove_file(&part)?;}
    let mut file=File::create_new(&part)?;
    let mut received=0u64;
    let result=network::stream(Host::Packages,&format!("/{}-{}",v.id,entry.name),|data|{
        check_cancel(cancel)?;received+=data.len() as u64;
        ensure!(received<=entry.size,"Package too large");
        file.write_all(data)?;progress(received);Ok(())
    });
    drop(file);
    if let Err(e)=result{let _=fs::remove_file(&part);return Err(e)}
    ensure!(matches_package(&part,entry,cancel)?,"Downloaded package failed integrity checks");
    fs::rename(&part,target)?;Ok(())
}
pub struct Download<'a>{
    pub installation:&'a Installation,pub cache:&'a Path,pub cancel:&'a AtomicBool,pub emit:Notify<'a>
}
impl Download<'_>{
    fn obtain(&self,build:&Version,pkg:&Package,done:u64,total:u64)->Result<PathBuf>{
        let target=self.cache.join(&pkg.hash);
        if matches_package(&target,pkg,self.cancel)? {return Ok(target)}
        if target.try_exists()?{fs::remove_file(&target)?;}
        let local_copy=local()?.join("Roblox/Downloads").join(&pkg.hash);
        if matches_package(&local_copy,pkg,self.cancel).unwrap_or(false){
            let mut output=File::create_new(&target)?;
            std::io::copy(&mut File::open(local_copy)?,&mut output)?;drop(output);
            if matches_package(&target,pkg,self.cancel)?{return Ok(target)}
            fs::remove_file(&target)?;
        }
        for attempt in 1..=3{
            check_cancel(self.cancel)?;
            let start=Instant::now();let mut last=0;
            let response=fetch(pkg,build,&target,self.cancel,|bytes|{
                let ms=start.elapsed().as_millis() as u64;
                if ms>=last+180||bytes==pkg.size{
                    last=ms;let speed=bytes*1000/ms.max(1);
                    (self.emit)(json!({"phase":"Downloading","name":pkg.name,"done":done+bytes,"total":total,"speed":speed,"attempt":attempt}));
                }
            });
            match response{
                Ok(())=>return Ok(target),
                Err(e) if attempt==3=>return Err(e).with_context(||format!("Could not download {}",pkg.name)),
                Err(_)=>{check_cancel(self.cancel)?;std::thread::sleep(std::time::Duration::from_millis(300*attempt));}
            }
        }
        bail!("Download interrupted")
    }
    pub fn run(&self,build:&Version)->Result<()> {
        self.installation.prepare()?;mkdir(self.cache)?;
        let list=version::packages(build)?;
        let total=list.iter().map(|p|p.size).sum::<u64>();
        let stage=self.installation.stage()?;
        let mut done=0;
        for pkg in &list{
            check_cancel(self.cancel)?;
            (self.emit)(json!({"phase":"Downloading","name":pkg.name,"done":done,"total":total}));
            let p=self.obtain(build,pkg,done,total)?;
            done+=pkg.size;
            (self.emit)(json!({"phase":"Installing","name":pkg.name,"done":done,"total":total}));
            archive::unpack(&p,&stage.join(pkg.folder),pkg.expanded,self.cancel).with_context(||format!("Could not unpack {}",pkg.name))?;
        }
        state(self.emit,"Verifying files");
        finalize(&stage,build,self.cancel)?;
        check_cancel(self.cancel)?;
        ensure!(version::latest()?==*build,"Roblox published another update during setup. Retry to get the current release.");
        check_cancel(self.cancel)?;
        crate::launch::require_idle()?;
        self.installation.commit(build)?;
        // Keep only current, verified, content-addressed cache entries.
        for item in fs::read_dir(self.cache)?.flatten(){
            let name=item.file_name().to_string_lossy().to_string();
            if name.len()==32&&name.bytes().all(|c|c.is_ascii_hexdigit())&&!list.iter().any(|e|e.hash==name){let _=fs::remove_file(item.path());}
        }
        Ok(())
    }
}
pub fn finalize(stage:&Path,build:&Version,cancel:&AtomicBool)->Result<()>{
    publisher(&stage.join(PLAYER))?;
    let app=stage.join("AppSettings.xml");
    if !app.exists(){
        atomic(&app,b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Settings>\r\n<ContentFolder>content</ContentFolder>\r\n<BaseUrl>http://www.roblox.com</BaseUrl>\r\n</Settings>\r\n")?;
    }
    let files=inventory(stage,cancel)?;
    ensure!(files.contains_key(PLAYER),"Missing Player executable");
    write(&stage.join(".dl-files.json"),&Receipt{files,build:build.clone()})
}
