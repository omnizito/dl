use anyhow::{Result,ensure};
use crate::{install::Installation,storage::*,version::Version,flags::Flags};
pub fn apply(installation:&Installation,build:&Version,flags:&Flags)->Result<()>{
    ensure!(installation.current()?.as_ref()==Some(build),"The active version changed");
    let file=installation.dir(build)?.join("ClientSettings/ClientAppSettings.json");
    safe(&file)?;
    let json=crate::flags::generate(flags)?;
    write(&file,&json)?;
    ensure!(read::<serde_json::Value>(&file)?==json,"Configuration read-back failed");
    Ok(())
}
