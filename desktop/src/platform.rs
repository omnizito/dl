use anyhow::{Context,Result,bail,ensure};
use dl_core::{flags,storage::{self,wide},install::PLAYER};
use std::{collections::BTreeMap,ffi::OsStr,fs,io,os::windows::io::AsRawHandle,process::Child,path::Path,ptr::{null,null_mut}};
use windows::core::{Interface,PCWSTR};
use windows::Win32::{System::Com::*,UI::Shell::*};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND,FILETIME},Graphics::Gdi::*,
    System::{ProcessStatus::{K32GetProcessMemoryInfo,PROCESS_MEMORY_COUNTERS},Registry::*,SystemInformation::*,Threading::GetProcessTimes},
    UI::{Shell::ShellExecuteW,WindowsAndMessaging::SW_SHOWNORMAL}
};

fn reg_string(root:HKEY, key:&str, name:&str)->Result<Option<String>> {
    let mut buffer=[0u16;2048];
    let mut size=size_of_val(&buffer) as u32;
    let status=unsafe { RegGetValueW(root,wide(key).as_ptr(),wide(name).as_ptr(),RRF_RT_REG_SZ,
        null_mut(),buffer.as_mut_ptr().cast(),&mut size) };
    match status {
        ERROR_FILE_NOT_FOUND=>Ok(None),
        0=>Ok(Some(String::from_utf16(&buffer[..size as usize/2])?.trim_end_matches('\0').to_owned())),
        code=>Err(io::Error::from_raw_os_error(code as _).into())
    }
}

const STARTUP_NAME:&str="DL.DeepwokenLauncher";
pub fn startup(enabled:bool)->Result<()> {
    set_startup(r"Software\Microsoft\Windows\CurrentVersion\Run",enabled)
}

// One launcher-owned value. Never change another command, even with the same name.
fn set_startup(key_path:&str,enabled:bool)->Result<()> {
    let command=format!("\"{}\"",std::env::current_exe()?.to_str().context("Unsupported program path")?);
    let current=reg_string(HKEY_CURRENT_USER,key_path,STARTUP_NAME)?;
    ensure!(current.as_ref().is_none_or(|value|value==&command),"Another program already owns this startup entry");
    if enabled==current.is_some() {return Ok(())}
    unsafe {
        let mut key=null_mut();
        let code=RegOpenKeyExW(HKEY_CURRENT_USER,wide(key_path).as_ptr(),0,KEY_SET_VALUE,&mut key);
        if code!=0 {return Err(io::Error::from_raw_os_error(code as _).into())}
        let value=wide(command);
        let result=if enabled {
            RegSetValueExW(key,wide(STARTUP_NAME).as_ptr(),0,REG_SZ,value.as_ptr().cast(),(value.len()*2) as _)
        }else{RegDeleteValueW(key,wide(STARTUP_NAME).as_ptr())};
        RegCloseKey(key);
        if result!=0 {return Err(io::Error::from_raw_os_error(result as _).into())}
    }
    Ok(())
}

fn in_sta(action:impl FnOnce()->Result<()>+Send+'static)->Result<()> {
    // Use a dedicated STA. Do not disturb the COM apartment of a Tauri worker.
    std::thread::spawn(move||->Result<()>{
        struct Com;
        impl Drop for Com {fn drop(&mut self){unsafe{CoUninitialize()}}}
        unsafe { CoInitializeEx(None,COINIT_APARTMENTTHREADED).ok()?; }
        let _guard=Com;
        action()
    }).join().map_err(|_|anyhow::anyhow!("Could not create shortcut"))?
}

/// Create the optional desktop shortcut and say where it is.
pub fn shortcut()->Result<&'static str> {
    in_sta(||unsafe{
        let raw=SHGetKnownFolderPath(&FOLDERID_Desktop,KF_FLAG_DEFAULT,None)?;
        let desktop=raw.to_string();
        CoTaskMemFree(Some(raw.0.cast()));
        write_shortcut(Path::new(&desktop?))
    })?;
    Ok("Created Deepwoken (DL) on the desktop")
}

fn write_shortcut(desktop:&Path)->Result<()> {
    let target=desktop.join("Deepwoken (DL).lnk");
    storage::safe(&target)?;
    ensure!(!target.try_exists()?,"Deepwoken (DL).lnk already exists. No shortcut was replaced.");
    let temp=target.with_file_name(format!(".DL-{}-{}.lnk",std::process::id(),storage::now()));
    storage::safe(&temp)?;
    ensure!(!temp.try_exists()?,"Shortcut staging path in use");
    unsafe {
        let link:IShellLinkW=CoCreateInstance(&ShellLink,None,CLSCTX_INPROC_SERVER)?;
        let exe=std::env::current_exe()?;
        link.SetPath(PCWSTR(wide(&exe).as_ptr()))?;
        link.SetArguments(PCWSTR(wide("--launch").as_ptr()))?;
        link.SetDescription(PCWSTR(wide("Launch Deepwoken with DL").as_ptr()))?;
        link.SetIconLocation(PCWSTR(wide(&exe).as_ptr()),0)?;
        let save:IPersistFile=link.cast()?;
        save.Save(PCWSTR(wide(&temp).as_ptr()),true)?;
    }
    // A hard link only succeeds for a new name. The temporary file is on the same volume.
    let result=fs::hard_link(&temp,&target);
    let _=fs::remove_file(temp);
    result?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_has_only_the_fixed_argument_and_never_replaces_a_file()->Result<()> {
        in_sta(||{
            let desktop=tempfile::tempdir()?;
            let path=desktop.path().join("Deepwoken (DL).lnk");
            write_shortcut(desktop.path())?;
            let before=fs::read(&path)?;
            assert!(write_shortcut(desktop.path()).is_err());
            assert_eq!(fs::read(&path)?,before);
            assert_eq!(fs::read_dir(desktop.path())?.count(),1);
            unsafe {
                let link:IShellLinkW=CoCreateInstance(&ShellLink,None,CLSCTX_INPROC_SERVER)?;
                link.cast::<IPersistFile>()?.Load(PCWSTR(wide(&path).as_ptr()),STGM_READ)?;
                let mut target=[0u16;32768];
                let mut args=[0u16;256];
                link.GetPath(&mut target,null_mut(),0)?;
                link.GetArguments(&mut args)?;
                let target=String::from_utf16(&target)?;
                assert_eq!(Path::new(target.trim_end_matches('\0')),std::env::current_exe()?);
                assert_eq!(String::from_utf16(&args)?.trim_end_matches('\0'),"--launch");
            }
            Ok(())
        })
    }

    #[test]
    #[ignore="Uses a disposable volatile HKCU key, never the Windows Run key"]
    fn startup_only_removes_its_own_quoted_command()->Result<()> {
        let path=format!(r"Software\DL-startup-test-{}-{}",std::process::id(),storage::now());
        struct TestKey(HKEY,Vec<u16>);
        impl Drop for TestKey {
            fn drop(&mut self) {
                unsafe { RegCloseKey(self.0); RegDeleteKeyW(HKEY_CURRENT_USER,self.1.as_ptr()); }
            }
        }
        let mut key=null_mut();
        let mut disposition=0;
        unsafe {
            let status=RegCreateKeyExW(HKEY_CURRENT_USER,wide(&path).as_ptr(),0,null(),
                REG_OPTION_VOLATILE,KEY_SET_VALUE,null(),&mut key,&mut disposition);
            ensure!(status==0,"Could not create the disposable registry key ({status})");
            if disposition!=REG_CREATED_NEW_KEY {
                RegCloseKey(key);
                bail!("Startup test key already exists")
            }
        }
        let _guard=TestKey(key,wide(&path));
        let read=||reg_string(HKEY_CURRENT_USER,&path,STARTUP_NAME);
        set_startup(&path,true)?;
        set_startup(&path,true)?;
        assert_eq!(read()?,Some(format!("\"{}\"",std::env::current_exe()?.display())));
        set_startup(&path,false)?;
        set_startup(&path,false)?;
        assert_eq!(read()?,None);
        let other=wide("unrelated");
        unsafe {
            assert_eq!(RegSetValueExW(key,wide(STARTUP_NAME).as_ptr(),0,REG_SZ,
                other.as_ptr().cast(),(other.len()*2) as _),0);
        }
        for enabled in [false,true] {
            assert!(set_startup(&path,enabled).is_err());
            assert_eq!(read()?.as_deref(),Some("unrelated"));
        }
        Ok(())
    }
}

/// Start a program in its own folder. ShellExecute also handles a UAC prompt if the program requests one.
pub fn run(exe:&Path)->Result<()> {run_with(exe,"")}
/// Start a program with fixed arguments chosen by DL, never by IPC.
pub fn run_with(exe:&Path,args:&str)->Result<()> {
    let dir=exe.parent().context("Unsupported program path")?;
    let params=wide(args);
    let code=unsafe {ShellExecuteW(null_mut(),wide("open").as_ptr(),wide(exe).as_ptr(),if args.is_empty(){null()}else{params.as_ptr()},wide(dir).as_ptr(),SW_SHOWNORMAL)};
    ensure!(code as isize>32,"Windows could not start {}",exe.display());
    Ok(())
}

fn shell_open(target:&OsStr)->Result<()> {
    let code=unsafe {ShellExecuteW(null_mut(),wide("open").as_ptr(),wide(target).as_ptr(),null(),null(),SW_SHOWNORMAL)};
    ensure!(code as isize>32,"Windows could not open this location");
    Ok(())
}
pub fn folder(p:&Path)->Result<()> {
    storage::safe(p)?;
    ensure!(p.is_dir(),"This folder is unavailable");
    shell_open(p.as_os_str())
}
pub fn source(name:&str)->Result<()> {
    let Some(url)=flags::registry().sources.get(name) else {bail!("Unknown source")};
    shell_open(OsStr::new(url))
}

/// Open a DL-built https address in the default browser.
pub fn web(url:&str)->Result<()> {shell_open(OsStr::new(url))}

pub fn standard()->Option<String> {
    let versions=storage::local().ok()?.join("Roblox/Versions");
    storage::safe(&versions).ok()?;
    fs::read_dir(versions).ok()?.flatten().filter_map(|entry|{
        let name=entry.file_name().to_str()?.to_owned();
        let id=name.strip_prefix("version-")?;
        if id.len()!=16 || !id.bytes().all(|c|c.is_ascii_hexdigit()) {return None;}
        let exe=entry.path().join(PLAYER);
        storage::safe(&exe).ok()?;
        let meta=exe.metadata().ok()?;
        meta.is_file().then_some((meta.modified().ok()?,name))
    }).max().map(|(_,name)|name)
}

pub fn hardware()->BTreeMap<&'static str,String>{
    let mut info=BTreeMap::new();
    for k in ["CPU","GPU","Total RAM","Available RAM","Resolution","Refresh rate"]{
        info.insert(k,"Unavailable".into());
    }
    if let Ok(Some(cpu))=reg_string(HKEY_LOCAL_MACHINE,r"HARDWARE\DESCRIPTION\System\CentralProcessor\0","ProcessorNameString"){
        info.insert("CPU",cpu.trim().into());
    }
    unsafe {
        let mut m=MEMORYSTATUSEX{dwLength:size_of::<MEMORYSTATUSEX>() as u32,..Default::default()};
        if GlobalMemoryStatusEx(&mut m)!=0 {
            for (key,n) in [("Total RAM",m.ullTotalPhys),("Available RAM",m.ullAvailPhys)]{
                info.insert(key,format!("{:.1} GiB",n as f64/1073741824.0));
            }
        }
        let mut d=DISPLAY_DEVICEW{cb:size_of::<DISPLAY_DEVICEW>() as u32,..Default::default()};
        for i in 0..64{
            if EnumDisplayDevicesW(null(),i,&mut d,0)==0 {break}
            if d.StateFlags&DISPLAY_DEVICE_PRIMARY_DEVICE!=0 {
                info.insert("GPU",String::from_utf16_lossy(&d.DeviceString).trim_end_matches('\0').into());
                let mut mode=DEVMODEW{dmSize:size_of::<DEVMODEW>() as u16,..Default::default()};
                if EnumDisplaySettingsW(d.DeviceName.as_ptr(),ENUM_CURRENT_SETTINGS,&mut mode)!=0{
                    info.insert("Resolution",format!("{} × {}",mode.dmPelsWidth,mode.dmPelsHeight));
                    if mode.dmDisplayFrequency>1 {info.insert("Refresh rate",format!("{} Hz",mode.dmDisplayFrequency));}
                }
                break
            }
        }
    }
    info
}

/// The running executable.
pub fn program()->Result<std::path::PathBuf> {Ok(std::env::current_exe()?)}
/// The portable build replaces itself. An installed copy runs the new installer.
pub fn self_update()->bool {program().is_ok_and(|exe|dl_core::selfupdate::is_portable(&exe))}
/// Windows needs no permission to run a downloaded program.
pub fn executable(_:&Path)->Result<()> {Ok(())}
/// Wait up to 30 seconds for a closing DL.
pub fn wait_for_exit(pid:u32) {
    use windows_sys::Win32::{Foundation::CloseHandle,System::Threading::{OpenProcess,WaitForSingleObject,PROCESS_SYNCHRONIZE}};
    unsafe {
        let handle=OpenProcess(PROCESS_SYNCHRONIZE,0,pid);
        if !handle.is_null(){WaitForSingleObject(handle,30_000);CloseHandle(handle);}
    }
}
/// Extra programs are Windows executables.
pub fn accepted_program(_:&Path,name:&str)->Result<()> {
    ensure!(name.to_ascii_lowercase().ends_with(".exe"),"Choose a program (.exe)");
    Ok(())
}

/// Processor seconds and peak memory in MiB of the Player.
pub fn usage(child:&Child)->(Option<f64>,Option<f64>){
    let h=child.as_raw_handle();
    let mut m=PROCESS_MEMORY_COUNTERS{cb:size_of::<PROCESS_MEMORY_COUNTERS>() as u32,..Default::default()};
    let mem=unsafe{K32GetProcessMemoryInfo(h,&mut m,m.cb)};
    let ram=(mem!=0 && m.PeakWorkingSetSize>0).then_some(m.PeakWorkingSetSize as f64/1048576.);
    let [mut start,mut end,mut kernel,mut user]=[FILETIME::default();4];
    let ticks=|t:FILETIME|((u64::from(t.dwHighDateTime)<<32)|u64::from(t.dwLowDateTime)) as f64;
    let ok=unsafe{GetProcessTimes(h,&mut start,&mut end,&mut kernel,&mut user)};
    let seconds=(ok!=0).then_some((ticks(kernel)+ticks(user))/1e7);
    (seconds,ram)
}
