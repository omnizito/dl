//! DL application state and desktop integration.
#[cfg_attr(target_os="linux",path="linux/platform.rs")]
mod platform;
mod sessions;
mod config;
mod player;
mod companion;
#[cfg_attr(target_os="linux",path="linux/hotkey.rs")]
mod hotkey;
mod notebook;
pub use hotkey::on_hotkey;

use anyhow::{Context,Result,bail,ensure};
use config::{Config,Preferences};
use dl_core::{VERSION,flags,selfupdate::{self,Release},install::Installation,profiles::{self,Library,Profile},storage::{self,now,read,write},version::Version,wiki};
use serde::Deserialize;
use serde_json::{Value,json};
use sessions::Session;
use std::{path::{Path,PathBuf},sync::{Arc,Mutex,MutexGuard,atomic::{AtomicBool,Ordering}},collections::BTreeMap};

pub type Emit=Arc<dyn Fn(Value)+Send+Sync>;

#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub enum WindowAction {Minimize,Maximize,Drag,Tray,Quit}

#[derive(Deserialize)]
#[serde(rename_all="camelCase",tag="method",content="payload",deny_unknown_fields)]
pub enum Request {
    Window(WindowAction),Direct,Snapshot,Cancel,Check,Auto,Launch,Install,Verify,Repair,Uninstall,
    Settings(Preferences),Reset,Library(Library),Import(String),Export(Profile),
    Location(bool),Recheck,Refresh,Open(Folder),Source(String),Shortcut,Frames(u64),Csv,
    ExportFlags(dl_core::flags::Flags),Companion(Companion),AppUpdate(AppUpdate),
    LaunchAs(String),Program(ProgramAction),Cache(CacheAction),Backup(BackupAction),Wiki(WikiAction),Notebook(NotebookAction),Regions
}

#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub enum NotebookAction { Load, Save(notebook::Notebook) }

/// Search terms and page titles only. The host is fixed in dl_core.
#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub enum WikiAction { Search(String), Page(String), Open(String) }

#[derive(Deserialize)]
pub enum CacheAction { Measure, Clear }

#[derive(Deserialize)]
pub enum BackupAction { Export, Import }

#[derive(Deserialize)]
#[serde(rename_all="camelCase")]
pub enum ProgramAction { Add, Remove(usize), Enable(usize,bool) }

#[derive(Deserialize)]
pub enum AppUpdate { Check, Install }

#[derive(Deserialize)]
pub enum Companion { Detect, Choose, Clear }

#[derive(Deserialize)]
pub enum Folder { Configuration, Installation, Logs, Exports }

struct State {
    config:Config,
    sessions:Vec<Session>,
    hardware:BTreeMap<&'static str,String>,
    latest:Option<Version>,
    log:Vec<String>,
    warning:Option<String>,
    failed:Option<&'static str>,
    app_latest:Option<Release>,
    running:bool,
}

pub struct Launcher {
    home:PathBuf,
    state:Mutex<State>,
    operation:Mutex<()>,
    cancel:AtomicBool,
}

fn load<T:serde::de::DeserializeOwned+Default>(path:&Path)->Result<T> {
    storage::safe(path)?;
    if path.try_exists()? {read(path).with_context(||format!("Could not read {}",path.display()))}else{Ok(T::default())}
}

impl Launcher {
    pub fn open()->Result<Arc<Self>> {
        let app=Self::at(storage::local()?.join("DeepwokenLauncher"))?;
        let mut state=app.state();
        if let Err(e)=hotkey::set(state.config.settings.hotkey()){state.warning.get_or_insert(format!("{e:#}"));}
        drop(state);
        Ok(app)
    }

    fn at(home:PathBuf)->Result<Arc<Self>>{
        storage::mkdir(&home.join("Configuration"))?;
        let mut config:Config=load(&home.join("Configuration/settings.json"))?;
        config.validate()?;
        config.migrate();
        if !config.settings.remember {config.library.active.clone_from(&config.library.default)}
        let sessions:Vec<Session>=load(&home.join("Configuration/sessions.json"))?;
        ensure!(sessions.len()<=sessions::LIMIT,"Invalid number of saved sessions");
        for session in &sessions {session.validate()?;}
        let mut warning=None;
        match Installation::location(&home,config.parent.as_deref()){
            Ok(dl) if dl.path().join("transaction.json").exists()=>{
                if let Err(e)=dl_core::launch::require_idle().and_then(|_|dl.recover()){
                    warning=Some(format!("Interrupted installation. {e}"));
                }
            }
            Err(e)=>warning=Some(format!("Dedicated location unavailable. {e}")),
            _=>{}
        }
        let log=load::<Vec<String>>(&home.join("Logs/activity.json")).unwrap_or_default();
        let state=State {config,sessions,log,warning,hardware:platform::hardware(),latest:None,failed:None,app_latest:None,running:false};
        Ok(Arc::new(Self{home,state:Mutex::new(state),operation:Mutex::new(()),cancel:AtomicBool::new(false)}))
    }

    fn state(&self)->MutexGuard<'_,State>{self.state.lock().unwrap_or_else(|e|e.into_inner())}
    pub fn busy(&self)->bool { self.operation.try_lock().is_err() }
    pub fn tray(&self)->bool {self.state().config.settings.tray}
    pub fn cancel(&self){self.cancel.store(true,Ordering::Release)}

    fn record(&self,message:&str){
        let mut s=self.state();
        s.log.insert(0,format!("{}  {message}",now()));
        s.log.truncate(80);
        let _=write(&self.home.join("Logs/activity.json"),&s.log);
    }

    fn location(&self)->Result<Installation>{
        Installation::location(&self.home,self.state().config.parent.as_deref())
    }

    fn snapshot(&self)->Value {
        let location=self.location();
        let state=self.state();
        let c=&state.config;
        let mut installed=None;
        let mut path=String::from("Location unavailable");
        let mut status="Location unavailable";
        if let Ok(dl)=location {
            path=dl.path().to_string_lossy().into_owned();
            status=match dl.current(){
                Ok(Some(v))=>{
                    installed=Some(v.version.clone());
                    if !dl.ready(&v){
                        "Repair required"
                    }else if state.latest.as_ref().is_some_and(|latest|*latest!=v){"Update available"}else{"Ready"}
                }
                Ok(None) if dl.is_owned()=>"Installation incomplete",
                Ok(None)=>"Not installed",
                Err(_) if dl.is_owned()=>"Repair required",
                Err(_) if dl.path().read_dir().is_ok_and(|mut dir|dir.next().is_none())=>"Not installed",
                Err(_)=>"Folder not managed by DL"
            };
        }
        json!({"library":c.library,"builtins":profiles::builtins(),"settings":c.settings,
            "path":path,"custom":c.parent.is_some(),"version":VERSION,"installed":installed,
            "latest":state.latest.as_ref().map(|v|&v.version),"standard":platform::standard(),
            "status":state.failed.unwrap_or(status),"hardware":state.hardware,"log":state.log,
            "sessions":state.sessions,"blocked":c.blocked,"checked":c.checked,"running":state.running,
            "warning":state.warning,"appUpdates":true,"platform":std::env::consts::OS,"globalKey":hotkey::available(),"selfUpdate":platform::self_update(),"deepbind":c.deepbind,"programs":c.programs.iter().map(|p|json!({"path":p.path,"enabled":p.enabled,"name":p.path.file_stem().map(|s|s.to_string_lossy())})).collect::<Vec<_>>(),
            "appUpdate":state.app_latest.as_ref().filter(|r|selfupdate::newer(&r.version,VERSION)).map(|r|&r.version)})
    }

    fn configure(&self,change:impl FnOnce(&mut Config))->Result<Value>{
        let mut s=self.state();
        let mut next=s.config.clone();
        change(&mut next);
        next.validate()?;
        let previous=s.config.settings.startup;
        let toggle=next.settings.startup!=previous;
        if toggle {platform::startup(next.settings.startup)?}
        let rekey=next.settings.hotkey()!=s.config.settings.hotkey();
        let saved=(||{
            if rekey {hotkey::set(next.settings.hotkey())?}
            write(&self.home.join("Configuration/settings.json"),&next)
        })();
        if let Err(error)=saved{
            if rekey {let _=hotkey::set(s.config.settings.hotkey());}
            if toggle {platform::startup(previous).context("Failed to restore the previous startup option")?;}
            return Err(error)
        }
        s.config=next;
        Ok(Value::Null)
    }

    fn change_location(&self,custom:bool)->Result<Value>{
        if let Ok(current)=self.location(){
            ensure!(!current.is_owned(),"Remove the dedicated Player first, including any incomplete installation");
        }
        let parent=if custom{
            let Some(folder)=rfd::FileDialog::new().set_title("Choose a parent folder for DL-Roblox").pick_folder() else{return Ok(Value::Null)};
            Some(storage::chosen(folder)?)
        }else{None};
        let next=Installation::location(&self.home,parent.as_deref())?;
        if next.path().try_exists()?{
            ensure!(next.path().read_dir()?.next().is_none() || next.is_owned(),"The destination already contains other files");
        }
        self.configure(|config|config.parent=parent)?;
        let mut s=self.state();
        s.warning=None;
        s.failed=None;
        Ok(json!("Dedicated location saved"))
    }

    fn export(&self,label:&str,ext:&str,bytes:&[u8])->Result<Value> {
        let name=format!("{label}-{}.{ext}",now());
        let path=self.home.join("Exports").join(&name);
        ensure!(!path.try_exists()?,"Export already exists. Try again.");
        storage::atomic(&path,bytes)?;
        Ok(json!(format!("Saved {name} in Exports")))
    }

    fn notebook(&self)->Result<notebook::Notebook>{load(&self.home.join("Configuration/notebook.json"))}

    fn save_notebook(&self,next:&notebook::Notebook)->Result<()>{
        next.validate()?;
        write(&self.home.join("Configuration/notebook.json"),next)
    }

    /// Everything a settings file holds: configuration plus builds.
    fn backup(&self)->Result<Vec<u8>>{
        let mut b=config::Backup::of(&self.state().config);
        b.notebook=Some(self.notebook()?);
        Ok(serde_json::to_vec_pretty(&b)?)
    }

    fn import_backup(&self)->Result<Value>{
        let Some(file)=rfd::FileDialog::new().set_title("Choose a DL settings file").add_filter("DL settings",&["json"]).pick_file() else{return Ok(Value::Null)};
        let file=storage::chosen(file)?;
        let mut backup:config::Backup=serde_json::from_slice(&storage::limited(&file,8*1024*1024)?).context("This is not a DL settings file")?;
        let mut next=self.state().config.clone();
        let imported=backup.notebook.take();
        if let Some(n)=&imported{n.validate()?;}
        let previous=self.notebook()?;
        let dropped=backup.apply(&mut next)?;
        // Keep the settings being replaced, so an import can be undone.
        self.export("dl-settings-before-import","json",&self.backup()?)?;
        if let Some(n)=&imported{self.save_notebook(n)?;}
        if let Err(e)=self.configure(|c|*c=next){
            if imported.is_some(){self.save_notebook(&previous)?;}
            return Err(e)
        }
        self.record("Imported DL settings");
        Ok(json!(if dropped==0{"Imported DL settings · previous settings saved in Exports".to_string()}else{format!("Imported DL settings · {dropped} program path{} not found on this PC were skipped",if dropped==1{""}else{"s"})}))
    }

    fn attach(&self,time:u64)->Result<Value>{
        let Some(file)=rfd::FileDialog::new().set_title("Choose a PresentMon capture").add_filter("Frame times",&["csv"]).pick_file() else{return Ok(Value::Null)};
        let file=storage::chosen(file)?;
        ensure!(file.extension().is_some_and(|e|e.eq_ignore_ascii_case("csv")),"Select a CSV file");
        let bytes=storage::limited(&file,64*1024*1024)?;
        let mut state=self.state();
        let mut sessions=state.sessions.clone();
        let target=sessions.iter_mut().find(|s|s.time==time).context("Session no longer available")?;
        target.attach(&bytes)?;
        write(&self.home.join("Configuration/sessions.json"),&sessions)?;
        state.sessions=sessions;
        Ok(json!("Frame times attached"))
    }

    fn install_update(&self,emit:&Emit)->Result<Value>{
        ensure!(!self.state().running,"Close the dedicated Player before updating DL");
        dl_core::download::state(emit.as_ref(),"Checking for DL updates");
        let release=selfupdate::latest()?;
        self.state().app_latest=Some(release.clone());
        ensure!(selfupdate::newer(&release.version,VERSION),"DL {VERSION} is already up to date");
        let progress=|done,total|emit(json!({"phase":"Downloading DL update","done":done,"total":total}));
        let cancelled=|e:anyhow::Error|if self.cancel.load(Ordering::Acquire){anyhow::anyhow!("DL update cancelled")}else{e};
        let exe=platform::program()?;
        if platform::self_update(){
            // Self-contained: stage beside the running program so the final rename stays on one volume.
            let dir=exe.parent().context("Unsupported program path")?;
            let staged=dir.join(format!(".DL-{}-update{}",release.version,std::env::consts::EXE_SUFFIX));
            selfupdate::download(&release,selfupdate::Kind::Portable,&staged,&self.cancel,progress).map_err(cancelled)?;
            platform::executable(&staged)?;
            selfupdate::replace_running(&exe,&staged)?;
            platform::run_with(&exe,&format!("--updated {}",std::process::id()))?;
            self.record(&format!("Updated portable DL to {}",release.version));
            return Ok(json!(format!("DL {} installed. DL will restart.",release.version)))
        }
        self.install_package(&release,progress,cancelled)
    }

    /// A system package belongs to the package manager, so DL only opens the release page.
    #[cfg(target_os="linux")]
    fn install_package(&self,release:&Release,_progress:impl FnMut(u64,u64),_cancelled:impl Fn(anyhow::Error)->anyhow::Error)->Result<Value>{
        platform::web(&release.page)?;
        Ok(json!(format!("Opened the DL {} release page. Install the new package from there.",release.version)))
    }

    #[cfg(windows)]
    fn install_package(&self,release:&Release,progress:impl FnMut(u64,u64),cancelled:impl Fn(anyhow::Error)->anyhow::Error)->Result<Value>{
        storage::mkdir(&self.home.join("Updates"))?;
        let installer=self.home.join("Updates").join(format!("DL_{}_x64-setup.exe",release.version));
        storage::safe(&installer)?;
        selfupdate::download(release,selfupdate::Kind::Installer,&installer,&self.cancel,progress).map_err(cancelled)?;
        platform::run(&installer)?;
        self.record(&format!("Started the DL {} installer",release.version));
        Ok(json!(format!("DL {} installer started. DL will close.",release.version)))
    }

    pub fn request(self:&Arc<Self>,request:Request,emit:Emit)->Result<Value>{
        use Request::*;
        // Cancellation and read-only snapshots remain available during network and file work.
        match request {
            Snapshot=>return Ok(self.snapshot()),
            Cancel=>{self.cancel();return Ok(Value::Null)},
            Window(_)|Direct=>bail!("Window command requires the native host"),
            Import(raw)=>return Ok(json!(profiles::import(&raw)?)),
            Cache(CacheAction::Measure)=>return self.cache_size(),
            // The user's own notes, editable while the Player runs or updates.
            Notebook(NotebookAction::Load)=>return Ok(json!(self.notebook()?)),
            Notebook(NotebookAction::Save(next))=>{self.save_notebook(&next)?;return Ok(Value::Null)}
            // Read-only pages, available while the Player runs or updates.
            Wiki(action)=>{
                ensure!(self.state().config.settings.wiki,"Turn on the Deepwoken Wiki module first");
                return match action{
                    WikiAction::Search(q)=>Ok(json!(wiki::search(&q)?)),
                    WikiAction::Page(name)=>Ok(json!(wiki::page(&name)?)),
                    WikiAction::Open(name)=>{platform::web(&wiki::address(&name)?)?;Ok(Value::Null)}
                }
            }
            // Region names for the picker. Contacted only while matchmaking is on.
            Regions=>{
                ensure!(self.state().config.settings.matchmaking,"Turn on better matchmaking first");
                return Ok(json!(dl_core::matchmaking::regions()?))
            }
            // A read-only check that may run beside a Player operation.
            AppUpdate(self::AppUpdate::Check)=>{
                let release=selfupdate::latest()?;
                let newer=selfupdate::newer(&release.version,VERSION);
                let version=release.version.clone();
                self.state().app_latest=Some(release);
                return Ok(json!(if newer{format!("DL {version} is available")}else{format!("DL {VERSION} is up to date")}))
            }
            _=>{}
        }
        let _operation=self.operation.try_lock().map_err(|_|anyhow::anyhow!("Wait for the current operation to finish"))?;
        self.cancel.store(false,Ordering::Release);
        match request {
            Settings(next)=>self.configure(|c|c.settings=next),
            Reset=>{self.configure(|c|c.settings=Preferences::default())?; Ok(json!("Settings restored"))}
            Library(next)=>self.configure(|c|c.library=next),
            Export(p)=>{p.validate()?;self.export("profile","json",&serde_json::to_vec_pretty(&p)?)}
            AppUpdate(_)=>self.install_update(&emit),
            Cache(_)=>self.clear_cache(),
            Backup(BackupAction::Export)=>self.export("dl-settings","json",&self.backup()?),
            Backup(BackupAction::Import)=>self.import_backup(),
            Program(action)=>{
                let added=match action{ProgramAction::Add=>match companion::choose_program()?{Some(p)=>Some(p),None=>return Ok(Value::Null)},_=>None};
                let mut message=String::new();
                let mut error=None;
                self.configure(|c|match action{
                    ProgramAction::Add=>{
                        let path=added.clone().expect("chosen above");
                        if c.programs.iter().any(|p|p.path==path){error=Some("This program is already in the list");return}
                        if c.programs.len()>=companion::PROGRAM_LIMIT{error=Some("Up to 8 extra programs");return}
                        message=format!("Added {}",path.file_stem().unwrap_or_default().to_string_lossy());
                        c.programs.push(config::Program{path,enabled:true});
                    }
                    ProgramAction::Remove(i) if i<c.programs.len()=>{c.programs.remove(i);message="Program removed".into();}
                    ProgramAction::Enable(i,on) if i<c.programs.len()=>c.programs[i].enabled=on,
                    _=>error=Some("Program no longer in the list")
                })?;
                if let Some(e)=error{bail!(e)}
                Ok(if message.is_empty(){Value::Null}else{json!(message)})
            }
            ExportFlags(f)=>{flags::validate(&f)?;self.export("fastflags","json",&serde_json::to_vec_pretty(&f)?)}
            Companion(action)=>{
                let path=match action{
                    self::Companion::Detect=>Some(companion::detect().context("Deepbind was not found in the usual install folders. Choose it manually.")?),
                    self::Companion::Choose=>match companion::choose()?{Some(p)=>Some(p),None=>return Ok(Value::Null)},
                    self::Companion::Clear=>None
                };
                let found=path.as_ref().map(|p|p.display().to_string());
                self.configure(|c|{if path.is_none(){c.settings.deepbind=false}c.deepbind=path})?;
                Ok(json!(found.map_or("Deepbind removed".into(),|p|format!("Deepbind set · {p}"))))
            }
            Csv=>self.export("sessions","csv",&sessions::export(&self.state().sessions)?),
            Frames(time)=>self.attach(time),
            Location(custom)=>self.change_location(custom),
            Refresh=>{self.state().hardware=platform::hardware();Ok(json!("Hardware refreshed"))}
            Recheck=>{
                let blocked=flags::check_live()?;
                let count=blocked.len();
                self.configure(|c|{c.checked=Some(now());c.blocked=blocked})?;
                self.record("FastFlag allowlist checked");
                Ok(json!(format!("Compatibility checked · {count} missing identifiers")))
            }
            Open(folder)=>{
                let path=match folder{
                    Folder::Installation=>{
                        let dl=self.location()?;
                        ensure!(dl.is_owned(),"Dedicated installation unavailable");
                        dl.path().to_owned()
                    }
                    other=>{
                        let p=self.home.join(match other {Folder::Configuration=>"Configuration",Folder::Logs=>"Logs",Folder::Exports=>"Exports",_=>unreachable!()});
                        storage::mkdir(&p)?;
                        p
                    }
                };
                platform::folder(&path)?;
                Ok(Value::Null)
            }
            Source(name)=>{platform::source(&name)?;Ok(Value::Null)}
            Shortcut=>Ok(json!(platform::shortcut()?)),
            Auto|Launch|LaunchAs(_)|Install|Verify|Check|Repair|Uninstall=>self.player(request,emit),
            _=>unreachable!()
        }
    }
}

/// After a portable update the new DL is started with `--updated <pid>`. Wait for that
/// process to exit so the single-instance check does not hand off to the closing copy.
pub fn updated_from(mut args:impl Iterator<Item=String>)->Option<u32> {
    args.next()?;
    if args.next().as_deref()!=Some("--updated"){return None}
    let pid=args.next()?.parse().ok()?;
    args.next().is_none().then_some(pid)
}

pub fn finish_update() {
    let Some(pid)=updated_from(std::env::args()) else {return};
    platform::wait_for_exit(pid);
    if let Ok(exe)=platform::program(){let _=std::fs::remove_file(selfupdate::previous(&exe));}
}

#[test]
fn update_restart_argument_is_exact(){
    let a=|v:&[&str]|updated_from(v.iter().map(|s|s.to_string()));
    assert_eq!(a(&["DL.exe","--updated","42"]),Some(42));
    assert_eq!(a(&["DL.exe","--updated","x"]),None);
    assert_eq!(a(&["DL.exe","--updated","42","--launch"]),None);
    assert_eq!(a(&["DL.exe","--launch"]),None);
}

mod cache;
#[cfg(test)]
mod tests;
