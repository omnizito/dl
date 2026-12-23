//! One optional system-wide key, registered with Windows only while the Wiki module is on.
//! RegisterHotKey reports that single key. DL installs no keyboard hook and reads no other input.
use anyhow::{Result,bail};
use std::{sync::{Arc,Mutex,OnceLock,mpsc},thread::JoinHandle};
use windows_sys::Win32::{System::Threading::GetCurrentThreadId,UI::{Input::KeyboardAndMouse::{MOD_CONTROL,MOD_NOREPEAT,MOD_SHIFT,RegisterHotKey,UnregisterHotKey},WindowsAndMessaging::{GetMessageW,MSG,PM_NOREMOVE,PeekMessageW,PostThreadMessageW,WM_HOTKEY,WM_QUIT}}};

type Action=Arc<dyn Fn()+Send+Sync>;
static ACTION:OnceLock<Action>=OnceLock::new();
static ACTIVE:Mutex<Option<(u32,JoinHandle<()>)>>=Mutex::new(None);

/// Keys offered in Modules. F9, F11 and F12 are left to Roblox.
fn code(key:&str)->Option<(u32,u32)>{
    Some(match key{
        "F2"=>(0,0x71),"F4"=>(0,0x73),"F6"=>(0,0x75),"F7"=>(0,0x76),"F8"=>(0,0x77),"F10"=>(0,0x79),
        "Ctrl+Shift+K"=>(MOD_CONTROL|MOD_SHIFT,0x4B),
        _=>return None
    })
}
pub fn accepted(key:&str)->bool{key=="Off" || code(key).is_some()}

/// Windows always supports a system-wide key.
pub fn available()->bool{true}

/// Called once by the window host with what the key should do.
pub fn on_hotkey(action:impl Fn()+Send+Sync+'static){let _=ACTION.set(Arc::new(action));}

/// Replace the registered key. None or "Off" releases it.
pub fn set(key:Option<&str>)->Result<()>{
    let mut active=ACTIVE.lock().unwrap_or_else(|e|e.into_inner());
    if let Some((id,thread))=active.take(){
        unsafe{PostThreadMessageW(id,WM_QUIT,0,0);}
        let _=thread.join();
    }
    let Some((modifiers,vk))=key.and_then(code) else {return Ok(())};
    let (ready,started)=mpsc::channel();
    let thread=std::thread::spawn(move||unsafe{
        let mut msg:MSG=std::mem::zeroed();
        // Create the message queue before another thread can post to it.
        PeekMessageW(&mut msg,std::ptr::null_mut(),0,0,PM_NOREMOVE);
        let registered=RegisterHotKey(std::ptr::null_mut(),1,modifiers|MOD_NOREPEAT,vk)!=0;
        let _=ready.send(registered.then(||GetCurrentThreadId()));
        if !registered{return}
        while GetMessageW(&mut msg,std::ptr::null_mut(),0,0)>0{
            // Run elsewhere so releasing the key never waits for the window.
            if msg.message==WM_HOTKEY && let Some(action)=ACTION.get().cloned(){std::thread::spawn(move||action());}
        }
        UnregisterHotKey(std::ptr::null_mut(),1);
    });
    match started.recv(){
        Ok(Some(id))=>{*active=Some((id,thread));Ok(())}
        _=>bail!("{} is already used by another program. Choose another key in Modules.",key.unwrap_or_default())
    }
}

#[test]
fn only_listed_keys_are_accepted(){
    for key in ["Off","F8","Ctrl+Shift+K"]{assert!(accepted(key))}
    for key in ["","W","F9","F12","Alt+F4"]{assert!(!accepted(key))}
}
