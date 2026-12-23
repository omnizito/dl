use super::*;
use dl_core::{download::{Download,state as progress},install::check_cancel,isolation,launch,matchmaking};
use std::process::Child;

impl Launcher {
    pub(super) fn player(self:&Arc<Self>,request:Request,emit:Emit)->Result<Value>{
        use Request::*;
        let notify=emit.as_ref();
        let config=self.state().config.clone();
        let profile=match &request{Launch=>Some(config.launch_profile(None)?),LaunchAs(name)=>Some(config.launch_profile(Some(name))?),_=>None};
        let launching=profile.is_some();
        let dl=self.location()?;
        if !matches!(request,Check){
            ensure!(!self.state().running,"Close the dedicated Player first");
            launch::require_idle()?;
            if !matches!(request,Uninstall) && dl.path().join("transaction.json").exists(){
                dl.recover()?;
            }
        }
        if matches!(request,Uninstall){
            dl.remove()?;
            // Only DL's own cache. Never touch the standard Roblox Downloads directory.
            let cache=self.home.join("Packages");
            if cache.try_exists()? {
                storage::safe(&cache)?;
                for entry in cache.read_dir()?{
                    let path=entry?.path();
                    let name=path.file_name().unwrap_or_default().to_string_lossy();
                    let hash=name.strip_suffix(".part").unwrap_or(&name);
                    if hash.len()==32 && hash.bytes().all(|c|c.is_ascii_hexdigit()) && storage::safe(&path).is_ok() && path.is_file() {
                        std::fs::remove_file(path)?;
                    }
                }
            }
            self.state().failed=None;
            self.record("Dedicated Player removed");
            return Ok(json!("Dedicated Player removed"))
        }
        if matches!(request,Verify) {
            let current=dl.current()?.context("Install or repair the dedicated Player first")?;
            self.verify(&dl,&current,&emit)?;
            return Ok(json!("Verified the signed Player and installed files"))
        }
        progress(notify,"Checking for updates");
        // The private source on Linux exists only after the first installation step.
        #[cfg(target_os="linux")]
        if !dl.is_owned(){
            if matches!(request,Auto){return Ok(Value::Null)}
            ensure!(!matches!(request,Check),"Install the dedicated Player first. DL checks Flathub from its own folder.");
            dl.prepare()?;
        }
        let latest=dl.latest(&self.cancel).context("Could not check the current production version")?;
        self.state().latest=Some(latest.clone());
        check_cancel(&self.cancel)?;
        if matches!(request,Check){return Ok(json!(format!("Latest production version · {}",latest.version)))}
        let current=match dl.current(){
            Ok(v)=>v,
            Err(_) if matches!(request,Repair) && dl.is_owned()=>None,
            Err(_) if dl.path().read_dir().is_ok_and(|mut dir|dir.next().is_none())=>None,
            Err(e)=>return Err(e)
        };
        if matches!(request,Auto) && (!config.settings.auto_update || current.is_none()){
            return Ok(Value::Null)
        }
        let changed=current.as_ref()!=Some(&latest);
        if launching && changed && current.is_some() && !config.settings.auto_update{
            bail!("A production update is required. Choose Update in Settings before launching.")
        }
        let replace=changed || matches!(request,Repair);
        if replace {
            progress(notify,if current.is_some(){"Updating dedicated client"}else{"Installing"});
            let download=Download{installation:&dl,cache:&self.home.join("Packages"),cancel:&self.cancel,emit:notify};
            if let Err(e)=download.run(&latest) {
                if self.cancel.load(Ordering::Acquire){
                    self.record("Installation cancelled");
                    bail!("Installation cancelled")
                }
                self.state().failed=Some("Installation failed");
                self.record("Dedicated installation failed");
                return Err(e);
            }
            self.state().failed=None;
            self.record("Dedicated Player installed and signature verified");
        }
        let Some(profile)=profile else {
            if matches!(request,Auto) && !replace{return Ok(Value::Null)}
            return Ok(json!(if replace{"Dedicated Player installed"}else{"Already on the current production version"}))
        };
        if !replace {
            self.verify(&dl,&latest,&emit)?;
            ensure!(dl.latest(&self.cancel)?==latest,"Roblox published an update. Retry to get the current release.");
        }
        check_cancel(&self.cancel)?;
        // Optional. Without a match, Roblox chooses the server as usual.
        let (server,place)=if config.settings.matchmaking{
            let region=&config.settings.region;
            let auto=region==matchmaking::AUTO;
            progress(notify,&if auto{"Searching for nearby servers".into()}else{format!("Searching for servers in {region}")});
            match matchmaking::find(region,&||check_cancel(&self.cancel)){
                Ok(found)=>{
                    self.record(&format!("Chose a server in {}",found.region));
                    let place=if auto||found.region==*region{format!(" Requested a server in {}.",found.region)}else{format!(" No open server found in {region}. Requested one in {}.",found.region)};
                    (Some(found.id),place)
                }
                Err(e)=>{
                    check_cancel(&self.cancel)?;
                    self.record("Better matchmaking found no server");
                    (None,format!(" Roblox chooses the server. {e}."))
                }
            }
        }else{(None,String::new())};
        check_cancel(&self.cancel)?;
        launch::require_idle()?;
        progress(notify,"Starting dedicated Player");
        isolation::apply(&dl,&latest,&profile.flags)?;
        let child=launch::start(&dl,&latest,server.as_ref())?;
        let session=config.settings.record.then(||Session::new(profile,latest.version,child.id()));
        self.state().running=true;
        self.record("Started dedicated Player · Join status unavailable");
        self.monitor(child,session,emit);
        // Deepbind is optional. A failure to open it never affects the Player launch.
        let companion=match (config.settings.deepbind,config.deepbind.as_deref()){
            (true,Some(path))=>match companion::open(path){
                Ok(true)=>{self.record("Opened Deepbind");" Deepbind opened.".to_owned()}
                Ok(false)=>" Deepbind is already running.".to_owned(),
                Err(e)=>{self.record("Deepbind could not be opened");format!(" Deepbind could not be opened. {e}")}
            },
            _=>String::new()
        };
        // Extra programs are optional too. Report the ones that failed without failing the launch.
        let mut failed=Vec::new();
        for program in config.programs.iter().filter(|p|p.enabled){
            let name=program.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            if let Err(e)=companion::open_program(&program.path){self.record(&format!("{name} could not be opened"));failed.push(format!("{name}: {e}"))}
        }
        let others=if failed.is_empty(){String::new()}else{format!(" Could not open {}.",failed.join("; "))};
        let with=match &request{LaunchAs(name)=>format!(" with {name}"),_=>String::new()};
        Ok(json!(format!("Player started{with}. Check the Roblox window for sign-in and join status.{place}{companion}{others}")))
    }

    fn verify(&self,dl:&Installation,v:&Version,emit:&Emit)->Result<()> {
        progress(emit.as_ref(),"Verifying files");
        if let Err(e)=dl.verify(v,&self.cancel){
            check_cancel(&self.cancel)?;
            self.state().failed=Some("Repair required");
            self.record("Verification failed");
            return Err(e);
        }
        self.state().failed=None;
        self.record("File inventory and signature verified");
        Ok(())
    }

    fn monitor(self:&Arc<Self>,mut child:Child,mut recording:Option<Session>,emit:Emit) {
        let launcher=self.clone();
        std::thread::spawn(move||{
            let result=(||->Result<()>{
                if let Some(session)=&mut recording {session.watch(&mut child)?;}
                child.wait()?;
                if let Some(session)=recording{
                    let mut state=launcher.state();
                    let mut sessions=state.sessions.clone();
                    sessions.insert(0,session);
                    sessions.truncate(sessions::LIMIT);
                    write(&launcher.home.join("Configuration/sessions.json"),&sessions)?;
                    state.sessions=sessions;
                }
                Ok(())
            })();
            launcher.state().running=false;
            launcher.record(if result.is_ok(){"Dedicated Player closed"}else{"Session monitoring or saving failed"});
            emit(json!({"phase":"Closed","ended":true,"error":result.err().map(|e|e.to_string())}));
        });
    }
}
