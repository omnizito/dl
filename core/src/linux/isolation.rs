use anyhow::{Result,ensure};
use serde_json::{Map,Value,json};
use crate::{install::Installation,storage::*,version::Version,flags::{self,Flags}};

/// Direct3D does not exist on Linux, so its preference stays in the profile but is not sent.
const WINDOWS_ONLY:&str="FFlagDebugGraphicsPreferD3D11";

/// Write the profile into the private Sober configuration. Only `fflags` and `use_opengl` belong
/// to DL. Other options, such as ones chosen in Sober's own settings, are kept.
pub fn apply(installation:&Installation,build:&Version,flags:&Flags)->Result<()>{
    ensure!(installation.current()?.as_ref()==Some(build),"The active version changed");
    let file=installation.config();
    safe(&file)?;
    let mut fflags=flags::generate(flags)?;
    if let Some(map)=fflags.as_object_mut(){map.remove(WINDOWS_ONLY);}
    let mut config=existing(&file)?;
    config.insert("fflags".into(),fflags);
    config.insert("use_opengl".into(),json!(flags::requested_renderer(flags)=="OpenGL"));
    let json=Value::Object(config);
    write(&file,&json)?;
    ensure!(read::<Value>(&file)?==json,"Configuration read-back failed");
    Ok(())
}
/// An unreadable file is set aside so that a damaged configuration cannot block a launch.
fn existing(file:&std::path::Path)->Result<Map<String,Value>>{
    if !file.try_exists()?{return Ok(Map::new())}
    let text=String::from_utf8_lossy(&limited(file,1024*1024)?).into_owned();
    if let Ok(Value::Object(map))=serde_json::from_str(&uncomment(&text)){return Ok(map)}
    let aside=file.with_extension("json.unreadable");
    safe(&aside)?;
    std::fs::rename(file,&aside)?;
    Ok(Map::new())
}
/// Sober accepts comments in its configuration. Remove them outside of strings.
fn uncomment(text:&str)->String{
    let mut out=String::with_capacity(text.len());
    let mut chars=text.chars().peekable();
    let mut quoted=false;
    while let Some(c)=chars.next(){
        if quoted{
            out.push(c);
            if c=='\\'{out.extend(chars.next())}else if c=='"'{quoted=false}
            continue
        }
        match (c,chars.peek()){
            ('/',Some('/'))=>for c in chars.by_ref(){if c=='\n'{out.push(c);break}},
            ('/',Some('*'))=>{
                chars.next();
                let mut last=' ';
                for c in chars.by_ref(){if last=='*'&&c=='/'{break}last=c}
            }
            _=>{quoted=c=='"';out.push(c)}
        }
    }
    out
}
#[test]
fn comments_are_removed_outside_of_strings(){
    let text="// top\n{\"a\":\"http://x\\\"//y\", /* b */ \"c\":1 // end\n}";
    assert_eq!(serde_json::from_str::<Value>(&uncomment(text)).unwrap(),json!({"a":"http://x\"//y","c":1}));
}
