//! The dedicated WindowsPlayer: staging, recovery and removal.
use super::*;
use anyhow::Result;
use install::{Installation, Receipt, PLAYER};
use serde_json::json;
use std::{fs, path::Path, collections::BTreeMap, sync::atomic::AtomicBool};
use storage::{write, read};
use version::Version;

fn build(n: u32) -> Version {
    Version { id: format!("version-{n:016x}"), version: format!("0.1.0.{n}") }
}

fn stage(dl:&Installation, v:&Version, data:&str) -> Result<()> {
    let path=dl.stage()?;
    fs::write(path.join(PLAYER),data)?;
    write(&path.join(".dl-files.json"), &Receipt {
        build:v.clone(), files:BTreeMap::from([(PLAYER.into(), "test only".into())])
    })
}

#[test]
fn refuse_unsafe_directories_and_zip_entries() -> Result<()> {
    let tmp=tempfile::tempdir()?;
    let standard=tmp.path().join("Roblox");
    fs::create_dir(&standard)?;
    for root in [standard.clone(),standard.join("Versions/DL-Roblox"),tmp.path().join("other"),tmp.path().join("../Roblox")] {
        assert!(Installation::checked(root,&standard).is_err());
    }
    for name in [r"relative",r"\\remote\files\Roblox",r"C:\foo.\Roblox",r"C:\foo\bar:stream",r"C:\foo\..\Roblox"] {
        assert!(storage::safe(Path::new(name)).is_err());
    }
    for entry in ["","../out","/absolute","C:/file","archive//name","foo/NUL.txt","dir/a:stream","..\\escape","x./file","x /a"] {
        assert!(!archive::valid(entry),"{entry}");
    }
    assert!(archive::valid("content/textures/normal.png"));
    let root=tmp.path().join("DL-Roblox");
    fs::create_dir(&root)?;
    fs::write(root.join("mine"),"untouched")?;
    let dl=Installation::checked(root.clone(),&standard)?;
    assert!(dl.prepare().is_err());
    assert!(dl.remove().is_err());
    assert_eq!(fs::read(root.join("mine"))?,b"untouched");
    Ok(())
}

#[test]
fn recover_on_both_sides_of_directory_swap() -> Result<()> {
    let tmp=tempfile::tempdir()?;
    let dl=Installation::location(tmp.path(),None)?;
    let v=build(1);
    stage(&dl,&v,"old")?;
    dl.commit(&v)?;
    stage(&dl,&v,"repair")?;
    let journal=dl.path().join("transaction.json");
    write(&journal,&v)?;
    fs::rename(dl.dir(&v)?,dl.path().join(".previous"))?;
    dl.recover()?;
    assert_eq!(fs::read(dl.dir(&v)?.join(PLAYER))?,b"old");
    let next=build(2);
    stage(&dl,&next,"new")?;
    write(&journal,&next)?;
    fs::rename(dl.path().join(".staging"),dl.dir(&next)?)?;
    dl.recover()?;
    assert_eq!(dl.current()?,Some(next));
    assert!(!journal.exists());
    Ok(())
}

#[test]
fn leftovers_skip_the_current_build_and_unrelated_names() -> Result<()> {
    let tmp=tempfile::tempdir()?;
    let dl=Installation::location(tmp.path(),None)?;
    assert!(dl.leftovers()?.is_empty());
    let (old,v)=(build(1),build(2));
    stage(&dl,&old,"old")?;
    dl.commit(&old)?;
    stage(&dl,&v,"new")?;
    dl.commit(&v)?;
    // commit removes the prior build; recreate one as if an earlier cleanup failed.
    fs::create_dir_all(dl.dir(&old)?)?;
    fs::write(dl.dir(&old)?.join(PLAYER),"old")?;
    fs::create_dir_all(dl.path().join("Versions/keep-me"))?;
    fs::create_dir_all(dl.path().join(".staging"))?;
    let mut found=dl.leftovers()?;found.sort();
    let mut expected=vec![dl.path().join(".staging"),dl.dir(&old)?];expected.sort();
    assert_eq!(found,expected);
    assert_eq!(storage::size(&dl.dir(&old)?),3);
    write(&dl.path().join("transaction.json"),&v)?;
    assert!(dl.leftovers()?.is_empty());
    Ok(())
}

#[test]
fn update_isolation_cancellation_and_removal() -> Result<()> {
    let tmp=tempfile::tempdir()?;
    let standard=tmp.path().join("Roblox");
    let config=standard.join("ClientSettings/ClientAppSettings.json");
    write(&config,&json!({"keep":"this"}))?;
    let before=fs::read(&config)?;
    let dl=Installation::checked(tmp.path().join("DL-Roblox"),&standard)?;
    let v=build(1);
    stage(&dl,&v,"test")?;
    dl.commit(&v)?;
    let flags=profiles::builtins()[1].flags.clone();
    isolation::apply(&dl,&v,&flags)?;
    let actual:flags::Flags=read(&dl.dir(&v)?.join("ClientSettings/ClientAppSettings.json"))?;
    assert_eq!(actual,flags);
    let next=build(2);
    assert!(dl.commit(&next).is_err());
    assert_eq!(dl.current()?,Some(v.clone()));
    assert!(dl.verify(&v,&AtomicBool::new(true)).is_err());
    assert!(dl.verify(&v,&AtomicBool::new(false)).is_err());
    stage(&dl,&next,"update")?;
    dl.commit(&next)?;
    assert!(!dl.dir(&v)?.exists());
    assert!(isolation::apply(&dl,&v,&flags).is_err());
    assert_eq!(fs::read(&config)?,before);
    fs::write(dl.path().join("keep.txt"),"unrelated")?;
    dl.remove()?;
    assert!(dl.path().join("keep.txt").is_file());
    assert!(!dl.path().join("Versions").exists());
    assert_eq!(fs::read(&config)?,before);
    Ok(())
}

#[test]
#[ignore = "Uses production HTTPS and a disposable installation, never starts Roblox"]
fn production_install() -> Result<()> {
    let tmp=tempfile::tempdir()?;
    launch::require_idle()?;
    let build=version::latest()?;
    println!("Production {} {}",build.version,build.id);
    let dl=Installation::location(tmp.path(),None)?;
    let cancel=AtomicBool::new(false);
    let cache=tmp.path().join("cache");
    let emit=|v:serde_json::Value|if v["phase"]=="Installing" {println!("{}",v["name"]);};
    let installer=download::Download {installation:&dl, cache:&cache, cancel:&cancel, emit:&emit};
    installer.run(&build)?;
    assert_eq!(dl.current()?,Some(build.clone()));
    dl.verify(&build,&cancel)?;
    isolation::apply(&dl,&build,&profiles::builtins()[1].flags)?;
    dl.verify(&build,&cancel)?;
    installer.run(&build)?;
    dl.verify(&build,&cancel)?;
    dl.remove()?;
    assert!(!dl.path().exists());
    Ok(())
}
