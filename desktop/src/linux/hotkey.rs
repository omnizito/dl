//! One optional system-wide key on X11, grabbed only while the Wiki module is on. X11 reports
//! that single key and DL reads no other input. Wayland lets no program grab a key, so there the
//! user binds `DL --wiki` in the settings of their desktop.
use anyhow::{Context,Result,bail};
use std::{sync::{Arc,Mutex,OnceLock},thread::JoinHandle};
use x11rb::{COPY_FROM_PARENT,connection::Connection,protocol::{Event,xproto::*},rust_connection::RustConnection};

type Action=Arc<dyn Fn()+Send+Sync>;
static ACTION:OnceLock<Action>=OnceLock::new();
struct Active{display:Arc<RustConnection>,window:Window,thread:JoinHandle<()>}
static ACTIVE:Mutex<Option<Active>>=Mutex::new(None);

/// Keys offered in Modules, as X11 key symbols. F9, F11 and F12 are left to Roblox.
fn code(key:&str)->Option<(ModMask,u32)>{
    let none=ModMask::from(0u16);
    Some(match key{
        "F2"=>(none,0xffbf),"F4"=>(none,0xffc1),"F6"=>(none,0xffc3),"F7"=>(none,0xffc4),"F8"=>(none,0xffc5),"F10"=>(none,0xffc7),
        "Ctrl+Shift+K"=>(ModMask::CONTROL|ModMask::SHIFT,0x6b),
        _=>return None
    })
}
pub fn accepted(key:&str)->bool{key=="Off" || code(key).is_some()}
pub(crate) fn wayland()->bool{
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v|!v.is_empty()) || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v|v=="wayland")
}
/// False on Wayland, where the interface explains `DL --wiki` instead.
pub fn available()->bool{!wayland() && std::env::var_os("DISPLAY").is_some_and(|v|!v.is_empty())}

/// Called once by the window host with what the key should do.
pub fn on_hotkey(action:impl Fn()+Send+Sync+'static){let _=ACTION.set(Arc::new(action));}

/// Replace the grabbed key. None or "Off" releases it.
pub fn set(key:Option<&str>)->Result<()>{
    let mut active=ACTIVE.lock().unwrap_or_else(|e|e.into_inner());
    if let Some(old)=active.take(){
        // Wake the waiting thread. Closing its connection releases the key.
        let stop=ClientMessageEvent::new(32,old.window,AtomEnum::STRING,[0u32;5]);
        let sent=old.display.send_event(false,old.window,EventMask::NO_EVENT,stop).is_ok() && old.display.flush().is_ok();
        drop(old.display);
        if sent{let _=old.thread.join();}
    }
    if !available(){return Ok(())}
    let Some((modifiers,symbol))=key.and_then(code) else {return Ok(())};
    let taken=||format!("{} is already used by another program. Choose another key in Modules.",key.unwrap_or_default());
    let (display,screen)=RustConnection::connect(None).context("The wiki key needs an X11 display")?;
    let root=display.setup().roots[screen].root;
    let (first,last)=(display.setup().min_keycode,display.setup().max_keycode);
    let map=display.get_keyboard_mapping(first,last-first+1)?.reply()?;
    let position=map.keysyms.chunks(usize::from(map.keysyms_per_keycode).max(1)).position(|k|k.contains(&symbol));
    let Some(keycode)=position.map(|i|first+i as u8) else {bail!("This keyboard has no {} key. Choose another key in Modules.",key.unwrap_or_default())};
    let window=display.generate_id()?;
    display.create_window(0,window,root,0,0,1,1,0,WindowClass::INPUT_ONLY,COPY_FROM_PARENT,&CreateWindowAux::new())?.check()?;
    // The key must also work while Caps Lock or Num Lock is on.
    for locks in [ModMask::from(0u16),ModMask::LOCK,ModMask::M2,ModMask::LOCK|ModMask::M2]{
        if display.grab_key(false,root,modifiers|locks,keycode,GrabMode::ASYNC,GrabMode::ASYNC)?.check().is_err(){bail!(taken())}
    }
    let display=Arc::new(display);
    let events=display.clone();
    let thread=std::thread::spawn(move||{
        let mut released=None;
        while let Ok(event)=events.wait_for_event(){
            match event{
                Event::ClientMessage(m) if m.window==window=>return,
                Event::KeyRelease(k)=>released=Some(k.time),
                // Holding the key repeats a release and a press with the same time.
                Event::KeyPress(k) if released!=Some(k.time)=>if let Some(action)=ACTION.get().cloned(){std::thread::spawn(move||action());},
                _=>()
            }
        }
    });
    *active=Some(Active{display,window,thread});
    Ok(())
}

#[test]
fn only_listed_keys_are_accepted(){
    for key in ["Off","F8","Ctrl+Shift+K"]{assert!(accepted(key))}
    for key in ["","W","F9","F12","Alt+F4"]{assert!(!accepted(key))}
}

/// xvfb-run -a cargo test -p dl-desktop -- --ignored x11_key
#[test]
#[ignore="Needs a private X11 display, such as xvfb-run, and xdotool"]
fn x11_key_is_grabbed_replaced_and_released()->Result<()>{
    use std::sync::atomic::{AtomicU32,Ordering};
    static COUNT:AtomicU32=AtomicU32::new(0);
    on_hotkey(||{COUNT.fetch_add(1,Ordering::SeqCst);});
    let press=|key:&str|{
        std::process::Command::new("xdotool").args(["key",key]).status().expect("xdotool");
        std::thread::sleep(std::time::Duration::from_millis(250));
        COUNT.load(Ordering::SeqCst)
    };
    set(Some("F8"))?;
    assert_eq!((press("F8"),press("F7")),(1,1));
    set(Some("Ctrl+Shift+K"))?;
    assert_eq!((press("F8"),press("ctrl+shift+k")),(1,2));
    set(None)?;
    assert_eq!(press("ctrl+shift+k"),2);
    // A key held by another program is reported.
    let (other,screen)=RustConnection::connect(None)?;
    let root=other.setup().roots[screen].root;
    other.grab_key(false,root,ModMask::ANY,GRAB_ANY,GrabMode::ASYNC,GrabMode::ASYNC)?.check()?;
    assert!(set(Some("F8")).unwrap_err().to_string().contains("another program"));
    Ok(())
}
#[cfg(test)]
const GRAB_ANY:u8=0;
