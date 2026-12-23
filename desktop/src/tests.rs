use super::*;
fn send(app:&Arc<Launcher>,method:&str,payload:Value)->Result<Value>{
    let request=serde_json::from_value(json!({"method":method,"payload":payload}))?;
    app.request(request,Arc::new(|_|{}))
}

#[test]
fn settings_and_default_profile_survive_restart()->Result<()>{
    let dir=tempfile::tempdir()?;
    let app=Launcher::at(dir.path().into())?;
    let initial=send(&app,"snapshot",Value::Null)?;
    assert_eq!(initial["status"],"Not installed");
    let mut settings=initial["settings"].clone();
    settings["theme"]=json!("Light");
    settings["remember"]=json!(false);
    send(&app,"settings",settings.clone())?;
    let mut library=initial["library"].clone();
    library["active"]=json!("Competitive");
    library["default"]=json!("Visual Quality");
    send(&app,"library",library.clone())?;
    assert_eq!(app.snapshot()["library"],library);
    let next=Launcher::at(dir.path().into())?;
    assert_eq!(next.snapshot()["settings"],settings);
    assert_eq!(next.snapshot()["library"]["active"],"Visual Quality");
    send(&next,"reset",Value::Null)?;
    assert_eq!(next.snapshot()["settings"],initial["settings"]);
    assert_eq!(next.snapshot()["library"]["default"],"Visual Quality");
    Ok(())
}

#[test]
fn reject_paths_extra_keys_and_invalid_values()->Result<()>{
    let dir=tempfile::tempdir()?;
    let app=Launcher::at(dir.path().into())?;
    let initial=app.snapshot();
    for (method,payload) in [("launch",json!({"exe":"x"})),("source",json!("https://example.com")),
        ("open",json!("C:/")),("location",json!("C:/")),("exec",Value::Null),("frames",json!("../other")),
        ("window",json!("http://example.org")),("settings",json!({"startup":true})),("library",json!({})),
        ("import",json!("{\"X\":\"True\"}")),("export",json!({"name":"x","flags":{},"path":"output"}))]{
        assert!(send(&app,method,payload).is_err(),"{method}");
    }
    for (field,val) in [("theme",json!("unknown")),("intensity",json!(101)),("accent",json!("#fff")),("region",json!("a\nb")),("path",json!("other"))] {
        let mut settings=initial["settings"].clone();
        settings[field]=val;
        assert!(send(&app,"settings",settings).is_err());
    }
    assert_eq!(app.snapshot()["settings"],initial["settings"]);
    assert!(!dir.path().join("Roblox").exists());
    Ok(())
}

#[test]
fn cancel_and_read_while_busy_without_second_install()->Result<()>{
    let tmp=tempfile::tempdir()?;
    let app=Launcher::at(tmp.path().into())?;
    let _operation=app.operation.lock().unwrap();
    assert!(app.busy());
    assert!(send(&app,"install",Value::Null).is_err());
    assert_eq!(send(&app,"snapshot",Value::Null)?["running"],false);
    send(&app,"cancel",Value::Null)?;
    assert!(app.cancel.load(Ordering::Acquire));
    Ok(())
}

#[test]
fn blocked_overrides_cannot_reach_the_installer()->Result<()>{
    let tmp=tempfile::tempdir()?;
    let app=Launcher::at(tmp.path().into())?;
    app.configure(|c|{
        c.library.active="Competitive".into();
        c.blocked.insert("DFIntTextureQualityOverride".into());
    })?;
    let app=Launcher::at(tmp.path().into())?;
    assert!(send(&app,"launch",Value::Null).unwrap_err().to_string().contains("allowlist"));
    assert!(!tmp.path().join("Roblox").exists());
    Ok(())
}

#[test]
fn settings_backup_round_trip_drops_missing_programs()->Result<()>{
    let dir=tempfile::tempdir()?;
    let program=dir.path().join("Helper.exe");
    std::fs::write(&program,"")?;
    platform::executable(&program)?;
    let mut source=Config::default();
    source.settings.seen="0.1.0".into();
    source.settings.tray=true;
    source.programs=vec![config::Program{path:program.clone(),enabled:true},config::Program{path:dir.path().join("Gone.exe"),enabled:true}];
    let text=serde_json::to_vec(&config::Backup::of(&source))?;
    let mut target=Config::default();
    target.settings.seen="0.1.6".into();
    let dropped=serde_json::from_slice::<config::Backup>(&text)?.apply(&mut target)?;
    assert_eq!(dropped,1);
    assert_eq!(target.programs.len(),1);
    assert_eq!(target.programs[0].path,program);
    assert!(target.settings.tray);
    assert_eq!(target.settings.seen,"0.1.6");
    let mut wrong:Value=serde_json::from_slice(&text)?;
    wrong["format"]=json!("other");
    assert!(serde_json::from_value::<config::Backup>(wrong)?.apply(&mut Config::default()).is_err());
    Ok(())
}

#[test]
fn notebook_is_saved_and_included_in_the_backup()->Result<()>{
    let dir=tempfile::tempdir()?;
    let app=Launcher::at(dir.path().into())?;
    assert_eq!(send(&app,"notebook",json!("load"))?,json!({"builds":[]}));
    let book=json!({"builds":[{"name":"Frost","aspect":"","oath":"Silentheart","weapon":"","armor":"","attributes":{"Agility":40},"mantras":["Ice Eruption"],"talents":[],"notes":""}]});
    send(&app,"notebook",json!({"save":book}))?;
    assert_eq!(send(&Launcher::at(dir.path().into())?,"notebook",json!("load"))?,book);
    assert!(send(&app,"notebook",json!({"save":{"builds":[],"path":"C:/"}})).is_err());
    assert_eq!(send(&app,"notebook",json!("load"))?,book);
    let saved:Value=serde_json::from_slice(&app.backup()?)?;
    assert_eq!(saved["notebook"],book);
    Ok(())
}
