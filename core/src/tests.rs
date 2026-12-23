use super::*;
use anyhow::Result;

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
#[ignore = "Reads the official Roblox forum"]
fn live_registry() -> Result<()> {
    let missing=flags::check_live()?;
    println!("Missing reviewed flags: {missing:?}");
    assert!(missing.is_empty());
    Ok(())
}
