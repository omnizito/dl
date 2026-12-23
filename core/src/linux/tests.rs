use crate::{*,install::Installation,storage::{read,write},version::Version};
use anyhow::{Context,Result,ensure};
use serde_json::{Value,json};
use std::{fs,path::{Path,PathBuf},process::Command,sync::atomic::AtomicBool};

fn build(n:u32)->Version{Version{id:format!("{n:064x}"),version:format!("1.0.{n}")}}

#[test]
fn refuse_unsafe_and_shared_directories()->Result<()>{
    let tmp=tempfile::tempdir()?;
    let shared=[tmp.path().join("flatpak")];
    for root in [shared[0].clone(),shared[0].join("DL-Roblox"),tmp.path().join("other"),tmp.path().join("../Roblox"),"relative/Roblox".into()]{
        assert!(Installation::checked(root,&shared).is_err());
    }
    let link=tmp.path().join("link");
    fs::create_dir(tmp.path().join("real"))?;
    std::os::unix::fs::symlink(tmp.path().join("real"),&link)?;
    assert!(Installation::checked(link.join("DL-Roblox"),&shared).is_err());
    assert_eq!(storage::chosen(link.clone())?,tmp.path().canonicalize()?.join("real"));
    let root=tmp.path().join("DL-Roblox");
    fs::create_dir(&root)?;
    fs::write(root.join("mine"),"untouched")?;
    let dl=Installation::checked(root.clone(),&shared)?;
    assert!(dl.prepare().is_err());
    assert!(dl.remove().is_err());
    assert_eq!(fs::read(root.join("mine"))?,b"untouched");
    Ok(())
}

#[test]
fn records_and_flatpak_output_are_validated()->Result<()>{
    let id="ab".repeat(32);
    let text=format!("        ID: org.vinegarhq.Sober\n   Version: 1.7.2\n    Commit: {id}\n    Origin: flathub\n");
    assert_eq!(version::parse(&text)?,Version{id:id.clone(),version:"1.7.2".into()});
    assert_eq!(version::parse(&format!("Commit: {id}"))?.version,id[..12]);
    assert_eq!(version::parse(&format!("Commit: {id}\n  Date: 2026-12-16 20:26:13 +0000"))?.version,format!("2026-12-16-{}",&id[..7]));
    assert_eq!(version::parse(&format!("Active commit: {id}\n Latest commit: {}","cd".repeat(32)))?.id,id);
    assert!(version::parse("Commit: 1234").is_err());
    assert!(version::parse("").is_err());
    for bad in ["","1 2","../x","a\n"]{assert!(!version::plain(bad),"{bad}")}
    Ok(())
}

struct Repository{dir:PathBuf,home:PathBuf,key:String}
impl Repository{
    fn run(&self,program:&str,args:&[&str])->Result<String>{
        let out=Command::new(program).args(args).current_dir(&self.dir).env("LC_ALL","C").env("GNUPGHOME",&self.home).env("FLATPAK_USER_DIR",self.dir.join("unused")).output()?;
        ensure!(out.status.success(),"{program} {args:?}: {}",String::from_utf8_lossy(&out.stderr));
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
    fn export(&self,args:&[&str])->Result<()>{
        let (sign,home)=(format!("--gpg-sign={}",self.key),format!("--gpg-homedir={}",self.home.display()));
        self.run("flatpak",&[&["build-export",&sign,&home],args].concat())?;
        self.run("flatpak",&["build-update-repo",&sign,&home,"repo"])?;
        Ok(())
    }
    /// A signed repository with a stand-in for Sober that prints what it was given.
    fn new(dir:&Path)->Result<Self>{
        let mut repo=Self{dir:dir.into(),home:dir.join("gpg"),key:String::new()};
        fs::create_dir(&repo.home)?;
        repo.run("chmod",&["700","gpg"])?;
        repo.run("gpg",&["--batch","--quiet","--passphrase","","--quick-gen-key","dl-test","default","default","never"])?;
        repo.key=repo.run("gpg",&["--list-keys","--with-colons"])?.lines().find_map(|l|l.strip_prefix("fpr:")).context("No key")?.trim_matches(':').into();
        repo.run("gpg",&["--output","key.gpg","--export",&repo.key])?;
        let base="runtime=org.gnome.Platform/x86_64/51\nsdk=org.gnome.Platform/x86_64/51\n";
        fs::create_dir_all(dir.join("rt/usr/bin"))?;fs::create_dir_all(dir.join("rt/files"))?;
        fs::copy("/usr/bin/busybox",dir.join("rt/usr/bin/busybox")).context("Install busybox-static")?;
        for name in ["sh","sleep"]{std::os::unix::fs::symlink("busybox",dir.join("rt/usr/bin").join(name))?;}
        fs::write(dir.join("rt/metadata"),format!("[Runtime]\nname=org.gnome.Platform\n{base}"))?;
        repo.export(&["--runtime","repo","rt","51"])?;
        repo.publish(1)?;
        Ok(repo)
    }
    fn publish(&self,n:u32)->Result<()>{
        let app=self.dir.join("app");
        fs::create_dir_all(app.join("files/bin"))?;fs::create_dir_all(app.join("export"))?;
        fs::write(app.join("files/bin/sober"),format!("#!/bin/sh\n# build {n}\necho \"$*\" > $HOME/.var/app/org.vinegarhq.Sober/data/seen\nsleep 5\n"))?;
        self.run("chmod",&["-R","a+rX,u+x","app/files"])?;
        fs::write(app.join("metadata"),"[Application]\nname=org.vinegarhq.Sober\nruntime=org.gnome.Platform/x86_64/51\nsdk=org.gnome.Platform/x86_64/51\ncommand=sober\n")?;
        self.export(&["repo","app","stable"])
    }
}

/// Uses the real flatpak with a local signed repository. Needs flatpak, gpg, busybox-static and
/// a D-Bus session: dbus-run-session -- cargo test -p dl-core -- --ignored private_flatpak
#[test]
#[ignore="Needs flatpak, gpg, busybox-static and a D-Bus session. Never contacts Flathub"]
fn private_flatpak_install_update_tamper_launch_and_removal()->Result<()>{
    let tmp=tempfile::tempdir()?;
    let repo=Repository::new(tmp.path())?;
    let shared=[tmp.path().join("shared")];
    let make=||->Result<Installation>{Ok(Installation::checked(tmp.path().join("DL-Roblox"),&shared)?.with_remote(format!("file://{}/repo",tmp.path().display()),fs::read(tmp.path().join("key.gpg"))?))};
    let dl=make()?;
    let go=AtomicBool::new(false);
    dl.prepare()?;
    let first=dl.latest(&go)?;
    let phases=std::sync::Mutex::new(vec![]);
    let emit=|v:Value|phases.lock().unwrap().push(v);
    let download=download::Download{installation:&dl,cache:tmp.path(),cancel:&go,emit:&emit};
    // Cancelling before anything was installed leaves no record.
    let stop=AtomicBool::new(true);
    assert!(download::Download{cancel:&stop,installation:&dl,cache:tmp.path(),emit:&emit}.run(&first).is_err());
    assert_eq!(dl.current()?,None);
    download.run(&first)?;
    assert!(phases.lock().unwrap().iter().any(|v|v["name"]=="Sober"));
    assert_eq!(dl.current()?,Some(first.clone()));
    assert!(dl.ready(&first));
    dl.verify(&first,&go)?;
    assert!(dl.verify(&build(9),&go).is_err());

    // A changed file is found, and repair restores it.
    let program=dl.path().join("flatpak").join(install::REFERENCE).join(&first.id).join("files/bin/sober");
    let original=fs::read(&program)?;
    repo.run("chmod",&["u+w",program.to_str().unwrap()])?;
    fs::write(&program,"changed")?;
    assert!(dl.verify(&first,&go).unwrap_err().to_string().contains("Repair"));
    download.run(&first)?;
    assert_eq!(fs::read(&program)?,original);

    // Settings from Sober survive, and the profile is replaced as a whole.
    write(&dl.config(),&json!({"close_on_leave":false,"fflags":{"Old":"1"}}))?;
    let flags=profiles::builtins()[1].flags.clone();
    isolation::apply(&dl,&first,&flags)?;
    let config:Value=read(&dl.config())?;
    assert_eq!((&config["close_on_leave"],&config["fflags"],&config["use_opengl"]),(&json!(false),&json!(flags),&json!(false)));

    // The sandbox gets the fixed link and the private home.
    let mut child=launch::start(&dl,&first,None)?;
    std::thread::sleep(std::time::Duration::from_millis(700));
    assert!(launch::require_idle().is_err());
    assert!(child.wait()?.success());
    launch::require_idle()?;
    assert_eq!(fs::read_to_string(dl.home().join(".var/app/org.vinegarhq.Sober/data/seen"))?.trim(),launch::LINK);

    repo.publish(2)?;
    let next=dl.latest(&go)?;
    assert_ne!(next.id,first.id);
    download.run(&next)?;
    assert_eq!(dl.current()?,Some(next.clone()));
    assert!(!dl.ready(&first));
    assert!(isolation::apply(&dl,&first,&flags).is_err());

    // A redirected source is refused before anything is fetched from it.
    let config=dl.path().join("flatpak/repo/config");
    let text=fs::read_to_string(&config)?;
    fs::write(&config,text.replace("gpg-verify=true","gpg-verify=false").replace("/repo\n","/other\n"))?;
    assert!(dl.verify(&next,&go).is_err() && dl.latest(&go).is_err());
    dl.prepare()?;
    dl.verify(&next,&go)?;

    fs::write(dl.path().join("keep.txt"),"unrelated")?;
    dl.remove()?;
    assert_eq!(fs::read_dir(dl.path())?.count(),1);
    assert!(!shared[0].exists());
    Ok(())
}

#[test]
#[ignore="Reads Flathub and downloads Sober with its runtime. Never starts it"]
fn production_install()->Result<()>{
    let tmp=tempfile::tempdir()?;
    let dl=Installation::location(tmp.path(),None)?;
    let go=AtomicBool::new(false);
    dl.prepare()?;
    let build=dl.latest(&go)?;
    println!("Flathub {} {}",build.version,build.id);
    let emit=|v:Value|println!("{v}");
    download::Download{installation:&dl,cache:tmp.path(),cancel:&go,emit:&emit}.run(&build)?;
    assert_eq!(dl.current()?,Some(build.clone()));
    let start=std::time::Instant::now();
    dl.verify(&build,&go)?;
    println!("Verified {} MB in {:?}",storage::size(dl.path())/1048576,start.elapsed());
    isolation::apply(&dl,&build,&profiles::builtins()[1].flags)?;
    dl.verify(&build,&go)?;
    dl.remove()?;
    assert!(!dl.path().exists());
    Ok(())
}
