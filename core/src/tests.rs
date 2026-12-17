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
fn profiles_round_trip_and_reject_unreviewed_overrides() -> Result<()> {
    let mut lib=profiles::Library::default();
    lib.validate()?;
    for p in &lib.profiles {
        assert_eq!(&profiles::import(&serde_json::to_string(p)?)?,p);
        assert_eq!(profiles::import(&serde_json::to_string(&p.flags)?)?.flags,p.flags);
    }
    for raw in [r#"{"DFFlagTextureQualityOverrideEnabled":"True"}"#, r#"{"FIntDebugForceMSAASamples":2}"#,
                r#"{"FFlagDebugGraphicsPreferVulkan":"False"}"#, r#"{"FIntDebugForceMSAASamples":"8"}"#,
                r#"{"FFlagDebugGraphicsPreferVulkan":"True","FFlagDebugGraphicsPreferOpenGL":"True"}"#,
                r#"{"path":"C:"}"#,r#"{"name":"=formula","flags":{}}"#,r#"{"name":"foo","flags":{},"extra":true}"#] {
        assert!(profiles::import(raw).is_err(),"{raw}");
    }
    assert!(profiles::import(&" ".repeat(65537)).is_err());
    for level in 1..=21 {
        assert!(profiles::import(&format!(r#"{{"DFIntDebugFRMQualityLevelOverride":"{level}"}}"#)).is_ok());
    }
    for level in ["0","22","7.5","07"] {
        assert!(profiles::import(&format!(r#"{{"DFIntDebugFRMQualityLevelOverride":"{level}"}}"#)).is_err());
    }
    for (flag,label) in [("FFlagDebugGraphicsPreferVulkan","Vulkan"),("FFlagDebugGraphicsPreferOpenGL","OpenGL")] {
        let imported=profiles::import(&format!(r#"{{"{flag}":"True"}}"#))?;
        assert_eq!(flags::requested_renderer(&imported.flags),label);
    }
    // Use-at-your-own-risk groups: whole-number ranges per identifier and single-value debug flags.
    for raw in [r#"{"FFlagDebugSkyGray":"True","DFFlagDebugPauseVoxelizer":"True"}"#,
                r#"{"FIntFRMMinGrassDistance":"0","FIntFRMMaxGrassDistance":"0","FIntGrassMovementReducedMotionFactor":"0"}"#,
                r#"{"DFIntCSGLevelOfDetailSwitchingDistance":"0","DFIntCSGLevelOfDetailSwitchingDistanceL34":"10000"}"#,
                r#"{"FIntFRMMaxGrassDistance":"250"}"#] {
        assert!(profiles::import(raw).is_ok(),"{raw}");
    }
    for raw in [r#"{"FFlagDebugSkyGray":"False"}"#,r#"{"FIntFRMMaxGrassDistance":"-1"}"#,r#"{"FIntFRMMaxGrassDistance":"1001"}"#,
                r#"{"FIntFRMMaxGrassDistance":"07"}"#,r#"{"FIntFRMMaxGrassDistance":"1.5"}"#,r#"{"FIntFRMMaxGrassDistance":0}"#,
                r#"{"DFIntCSGLevelOfDetailSwitchingDistanceL12":"10001"}"#,r#"{"FFlagDebugSkyGray":"True","FFlagUnreviewed":"True"}"#] {
        assert!(profiles::import(raw).is_err(),"{raw}");
    }
    lib.profiles.push(profiles::Profile{name:"dEfault".into(),flags:Default::default()});
    assert!(lib.validate().is_err());
    lib.profiles.pop();
    lib.profiles[0].flags=lib.profiles[1].flags.clone();
    assert!(lib.validate().is_err());
    Ok(())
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

#[test]
#[ignore = "Reads the official Roblox forum"]
fn live_registry() -> Result<()> {
    let missing=flags::check_live()?;
    println!("Missing reviewed flags: {missing:?}");
    assert!(missing.is_empty());
    Ok(())
}
