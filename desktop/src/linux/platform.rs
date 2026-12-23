//! Linux desktop integration. DL only writes files that carry its own marker line.
use anyhow::{Context,Result,bail,ensure};
use dl_core::{flags,host,install,storage};
use std::{collections::{BTreeMap,HashMap},ffi::OsStr,fs,os::unix::fs::PermissionsExt,path::{Path,PathBuf},process::{Child,Stdio},time::{Duration,Instant}};

const OWNED:&str="X-DL-Owned=true";
const ICON:&[u8]=include_bytes!("../../../assets/icon.png");

pub fn program()->Result<PathBuf>{Ok(host::program()?)}
/// Only the AppImage can replace itself. Other copies belong to a package manager.
pub fn self_update()->bool{host::appimage().is_some()}
pub fn executable(p:&Path)->Result<()>{Ok(fs::set_permissions(p,fs::Permissions::from_mode(0o755))?)}
pub fn wait_for_exit(pid:u32){
    let start=Instant::now();
    while start.elapsed()<Duration::from_secs(30) && Path::new(&format!("/proc/{pid}")).exists(){std::thread::sleep(Duration::from_millis(100))}
}

/// Quote a path for the Exec key of a desktop entry.
fn quoted(program:&Path)->Result<String>{
    let text=program.to_str().filter(|t|!t.chars().any(char::is_control)).context("Unsupported program path")?;
    let mut out=String::from("\"");
    for c in text.chars(){
        match c{
            // Escaped once for the argument and once more for the key's string value.
            '\\'=>out.push_str("\\\\\\\\"),
            '"'|'`'|'$'=>{out.push_str("\\\\");out.push(c)}
            '%'=>out.push_str("%%"),
            _=>out.push(c)
        }
    }
    out.push('"');
    Ok(out)
}
fn entry(name:&str,comment:&str,command:&str,icon:&Path)->String{
    format!("[Desktop Entry]\nType=Application\nName={name}\nComment={comment}\nExec={command}\nIcon={}\nTerminal=false\nCategories=Game;\n{OWNED}\n",icon.display())
}
fn owned(file:&Path)->bool{storage::limited(file,64*1024).is_ok_and(|b|String::from_utf8_lossy(&b).lines().any(|l|l==OWNED))}
/// The icon stays outside the program, because an AppImage is only mounted while it runs.
fn icon()->Result<PathBuf>{
    let file=storage::local()?.join("DeepwokenLauncher/icon.png");
    if storage::limited(&file,ICON.len() as u64).ok().as_deref()!=Some(ICON){storage::atomic(&file,ICON)?}
    Ok(file)
}
/// Configuration folders are often links into a dotfiles folder.
fn folder_for(dir:PathBuf)->Result<PathBuf>{fs::create_dir_all(&dir)?;storage::chosen(dir)}

pub fn startup(enabled:bool)->Result<()>{
    let config=match std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p|p.is_absolute()){Some(p)=>p,None=>storage::user()?.join(".config")};
    let icon=if enabled{icon()?}else{PathBuf::new()};
    set_startup(&folder_for(config.join("autostart"))?,enabled,&program()?,&icon)
}
fn set_startup(dir:&Path,enabled:bool,program:&Path,icon:&Path)->Result<()>{
    let file=dir.join("dl-deepwoken-launcher.desktop");
    let exists=fs::symlink_metadata(&file).is_ok();
    ensure!(!exists||owned(&file),"Another program already owns this startup entry");
    if enabled{storage::atomic(&file,entry("DL","Deepwoken Launcher",&quoted(program)?,icon).as_bytes())}
    else if exists{Ok(fs::remove_file(&file)?)}else{Ok(())}
}

/// Add Deepwoken to the applications menu. Many Linux desktops show no desktop icons.
pub fn shortcut()->Result<&'static str>{
    write_shortcut(&folder_for(storage::local()?.join("applications"))?,&program()?,&icon()?)?;
    Ok("Added Deepwoken (DL) to the applications menu")
}
fn write_shortcut(dir:&Path,program:&Path,icon:&Path)->Result<()>{
    let file=dir.join("deepwoken-dl.desktop");
    ensure!(fs::symlink_metadata(&file).is_err()||owned(&file),"deepwoken-dl.desktop already exists. No shortcut was replaced.");
    storage::atomic(&file,entry("Deepwoken (DL)","Launch Deepwoken with DL",&(quoted(program)?+" --launch"),icon).as_bytes())
}

pub fn accepted_program(path:&Path,_:&str)->Result<()>{
    ensure!(fs::metadata(path).map_or(true,|m|!m.is_file()||m.permissions().mode()&0o111!=0),"Choose a program that can be run");
    Ok(())
}
/// Start a program in its own folder.
pub fn run(exe:&Path)->Result<()>{run_with(exe,"")}
/// Start a program with fixed arguments chosen by DL, never by IPC.
pub fn run_with(exe:&Path,args:&str)->Result<()>{
    let dir=exe.parent().context("Unsupported program path")?;
    let mut command=host::command(exe);
    command.args(args.split_whitespace()).current_dir(dir);
    detach(command).with_context(||format!("Linux could not start {}",exe.display()))
}
fn detach(mut command:std::process::Command)->Result<()>{
    let mut child=command.stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    std::thread::spawn(move||child.wait());
    Ok(())
}
fn open(target:&OsStr)->Result<()>{
    let mut command=host::command("xdg-open");
    command.arg(target);
    detach(command).context("Could not open this location. Install xdg-utils.")
}
pub fn folder(p:&Path)->Result<()>{
    storage::safe(p)?;
    ensure!(p.is_dir(),"This folder is unavailable");
    open(p.as_os_str())
}
pub fn source(name:&str)->Result<()>{
    let Some(url)=flags::registry().sources.get(name) else {bail!("Unknown source")};
    open(OsStr::new(url))
}
/// Open a DL-built https address in the default browser.
pub fn web(url:&str)->Result<()>{open(OsStr::new(url))}

/// The user's own Sober, for display only. DL never changes it.
pub fn standard()->Option<String>{
    [Some("/var/lib/flatpak".into()),storage::local().ok().map(|l|l.join("flatpak"))].into_iter().flatten()
        .any(|p:PathBuf|p.join("app").join(install::APP).is_dir()).then(||"Sober (Flatpak)".into())
}

fn processes()->HashMap<u32,(u32,f64)>{
    let ticks=100.0; // USER_HZ, fixed for every x86-64 Linux program.
    fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|entry|{
        let pid:u32=entry.file_name().to_str()?.parse().ok()?;
        let stat=fs::read_to_string(entry.path().join("stat")).ok()?;
        // The name in parentheses can hold spaces. Fields are counted after it.
        let fields:Vec<&str>=stat[stat.rfind(')')?+1..].split_whitespace().collect();
        let time:u64=fields.get(11..15)?.iter().filter_map(|v|v.parse::<u64>().ok()).sum();
        Some((pid,(fields.get(1)?.parse().ok()?,time as f64/ticks)))
    }).collect()
}
fn memory(pid:u32)->Option<f64>{
    let status=fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line=status.lines().find_map(|l|l.strip_prefix("VmRSS:"))?;
    Some(line.trim().trim_end_matches("kB").trim().parse::<f64>().ok()?/1024.)
}
/// Processor seconds and current memory in MiB of the whole sandbox, because the started
/// process is only the Flatpak wrapper. Finished children count through their parents.
pub fn usage(child:&Child)->(Option<f64>,Option<f64>){
    let all=processes();
    let mut group=vec![child.id()];
    let mut next=0;
    while next<group.len(){
        let parent=group[next];
        group.extend(all.iter().filter(|(_,(p,_))|*p==parent).map(|(pid,_)|*pid));
        next+=1;
    }
    let known:Vec<f64>=group.iter().filter_map(|pid|all.get(pid)).map(|(_,t)|*t).collect();
    let ram:f64=group.iter().filter_map(|pid|memory(*pid)).sum();
    ((!known.is_empty() && ram>0.).then(||known.iter().sum()),(ram>0.).then_some(ram))
}

fn lookup(ids:&str,vendor:&str,device:&str)->Option<String>{
    let mut lines=ids.lines().skip_while(|l|!l.starts_with(vendor)||l.starts_with('\t'));
    let maker=lines.next()?.split_once("  ")?.1.trim();
    let model=lines.take_while(|l|l.starts_with(['\t','#'])).find_map(|l|l.strip_prefix('\t')?.strip_prefix(device)?.strip_prefix("  "));
    Some(model.map_or_else(||maker.to_owned(),|m|format!("{maker} {m}")))
}
fn gpu()->Option<String>{
    let mut cards:Vec<_>=fs::read_dir("/sys/class/drm").ok()?.flatten().map(|e|e.path()).filter(|p|p.file_name().and_then(|n|n.to_str()).and_then(|n|n.strip_prefix("card")).is_some_and(|n|n.bytes().all(|b|b.is_ascii_digit()))).collect();
    cards.sort();
    let ids=["/usr/share/hwdata/pci.ids","/usr/share/misc/pci.ids"].iter().find_map(|p|fs::read(p).ok()).map(|b|String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let names:Vec<String>=cards.iter().filter_map(|card|{
        let id=|name:&str|fs::read_to_string(card.join("device").join(name)).ok().map(|v|v.trim().trim_start_matches("0x").to_owned());
        let (vendor,device)=(id("vendor")?,id("device")?);
        Some(lookup(&ids,&vendor,&device).unwrap_or_else(||match vendor.as_str(){"10de"=>"NVIDIA","1002"=>"AMD","8086"=>"Intel",_=>"PCI graphics"}.to_owned()+" "+&device))
    }).collect();
    (!names.is_empty()).then(||names.join(" · "))
}
/// The primary X11 screen. Wayland reports no reliable value to other programs.
fn screen()->Option<(String,Option<String>)>{
    if crate::hotkey::wayland(){return None}
    let output=host::command("xrandr").arg("--current").stderr(Stdio::null()).output().ok()?;
    current_mode(&String::from_utf8_lossy(&output.stdout))
}
fn current_mode(text:&str)->Option<(String,Option<String>)>{
    let blocks=|primary:bool|{
        let mut inside=false;
        text.lines().find_map(|line|{
            if !line.starts_with(' '){inside=line.contains(" connected") && (!primary||line.contains(" primary"));return None}
            let rate=line.split_whitespace().skip(1).find(|r|r.contains('*'));
            (inside && rate.is_some()).then(||(line.split_whitespace().next().unwrap_or_default().replace('x'," × "),
                rate.and_then(|r|r.trim_end_matches(['*','+']).parse::<f64>().ok()).filter(|r|*r>1.).map(|r|format!("{} Hz",r.round()))))
        })
    };
    blocks(true).or_else(||blocks(false))
}
pub fn hardware()->BTreeMap<&'static str,String>{
    let mut info:BTreeMap<_,_>=["CPU","GPU","Total RAM","Available RAM","Resolution","Refresh rate"].into_iter().map(|k|(k,"Unavailable".to_owned())).collect();
    let value=|file:&str,key:&str|fs::read_to_string(file).ok()?.lines().find_map(|l|{let (k,v)=l.split_once(':')?;(k.trim()==key).then(||v.trim().to_owned())});
    if let Some(cpu)=value("/proc/cpuinfo","model name"){info.insert("CPU",cpu);}
    for (key,field) in [("Total RAM","MemTotal"),("Available RAM","MemAvailable")]{
        if let Some(kb)=value("/proc/meminfo",field).and_then(|v|v.trim_end_matches("kB").trim().parse::<f64>().ok()){info.insert(key,format!("{:.1} GiB",kb/1048576.));}
    }
    if let Some(name)=gpu(){info.insert("GPU",name);}
    if let Some((size,rate))=screen(){
        info.insert("Resolution",size);
        if let Some(rate)=rate{info.insert("Refresh rate",rate);}
    }
    info
}

#[cfg(test)]
mod tests{
    use super::*;

    #[test]
    fn entries_are_quoted_marked_and_never_replace_other_files()->Result<()>{
        assert_eq!(quoted(Path::new("/opt/My $App/100%/a\"b\\c"))?,"\"/opt/My \\\\$App/100%%/a\\\\\"b\\\\\\\\c\"");
        assert!(quoted(Path::new("/opt/a\nExec=evil")).is_err());
        let dir=tempfile::tempdir()?;
        let (program,icon)=(Path::new("/opt/DL.AppImage"),Path::new("/x/icon.png"));
        write_shortcut(dir.path(),program,icon)?;
        write_shortcut(dir.path(),program,icon)?;
        let file=dir.path().join("deepwoken-dl.desktop");
        assert!(fs::read_to_string(&file)?.contains("\nExec=\"/opt/DL.AppImage\" --launch\n"));
        fs::write(&file,"mine")?;
        assert!(write_shortcut(dir.path(),program,icon).is_err());
        assert_eq!(fs::read_to_string(&file)?,"mine");

        let file=dir.path().join("dl-deepwoken-launcher.desktop");
        for enabled in [true,true,false,false]{
            set_startup(dir.path(),enabled,program,icon)?;
            assert_eq!(file.exists(),enabled);
        }
        fs::write(&file,"unrelated")?;
        for enabled in [true,false]{assert!(set_startup(dir.path(),enabled,program,icon).is_err());}
        assert_eq!(fs::read_to_string(&file)?,"unrelated");
        Ok(())
    }

    #[test]
    fn hardware_text_is_parsed(){
        let ids="# list\n10de  NVIDIA Corporation\n\t2504  GA106 [GeForce RTX 3060]\n\t\t1043 0000  Board\n1002  AMD\n\t2504  Other\n";
        assert_eq!(lookup(ids,"10de","2504").unwrap(),"NVIDIA Corporation GA106 [GeForce RTX 3060]");
        assert_eq!(lookup(ids,"1002","ffff").unwrap(),"AMD");
        assert_eq!(lookup(ids,"8086","2504"),None);
        let text="Screen 0: current 4480 x 1440\nHDMI-1 connected 1920x1080+2560+0\n   1920x1080     60.00*+\nDP-1 connected primary 2560x1440+0+0\n   2560x1440    143.97*+  59.95\n";
        assert_eq!(current_mode(text),Some(("2560 × 1440".into(),Some("144 Hz".into()))));
    }

    #[test]
    fn usage_covers_child_processes()->Result<()>{
        let mut child=std::process::Command::new("sh").args(["-c","sh -c 'i=0; while [ $i -lt 400000 ]; do i=$((i+1)); done; sleep 5'; true"]).spawn()?;
        std::thread::sleep(Duration::from_millis(2500));
        let (cpu,ram)=usage(&child);
        // End the grandchild first so that nothing outlives the test.
        for pid in processes().into_iter().filter(|(_,(p,_))|*p==child.id()).map(|(pid,_)|pid){
            for leaf in processes().into_iter().filter(|(_,(p,_))|*p==pid).map(|(p,_)|p){let _=std::process::Command::new("kill").arg(leaf.to_string()).status();}
        }
        child.kill()?;child.wait()?;
        assert!(cpu.is_some_and(|c|c>0.05),"{cpu:?}");
        assert!(ram.is_some_and(|m|m>0.1),"{ram:?}");
        Ok(())
    }
}
