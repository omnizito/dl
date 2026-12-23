#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use dl_desktop::{Emit,Launcher,Request,WindowAction};
use serde_json::{Value,json};
use std::sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}};
use tauri::{
    AppHandle,Manager,WebviewWindow,WebviewWindowBuilder,WindowEvent,
    ipc::Channel,menu::MenuBuilder,tray::{MouseButton,MouseButtonState,TrayIconBuilder,TrayIconEvent},
    webview::NewWindowResponse
};

struct Host {
    direct:AtomicBool,
    events:Mutex<Option<Channel<Value>>>,
    service:Mutex<Option<Arc<Launcher>>>
}

impl Host {
    fn send(&self,event:Value) {
        if let Some(channel)=self.events.lock().unwrap().as_ref() {
            let _=channel.send(event);
        }
    }
    fn launcher(&self)->Result<Arc<Launcher>,String> {
        let mut service=self.service.lock().unwrap();
        if let Some(active)=service.as_ref(){return Ok(active.clone())}
        let active=Launcher::open().map_err(|e|format!("{e:#}"))?;
        *service=Some(active.clone());
        Ok(active)
    }
    fn busy(&self)->bool {
        self.service.lock().unwrap().as_ref().is_some_and(|s|s.busy())
    }
}

/// The bundled page: tauri://localhost on Linux, tauri.localhost on Windows.
fn local(url:&tauri::Url)->bool {
    if cfg!(target_os="linux") {return url.scheme()=="tauri" && url.host_str()==Some("localhost") && url.port().is_none() && matches!(url.path(),""|"/"|"/index.html")}
    matches!(url.scheme(),"http"|"https") && url.host_str()==Some("tauri.localhost") &&
        url.port().is_none() && matches!(url.path(),"/"|"/index.html")
}

fn authorize(window:&WebviewWindow)->Result<(),String> {
    if window.label()=="main" && window.url().is_ok_and(|url|local(&url)) { Ok(()) }
    else { Err("DL commands require the local launcher window".into()) }
}

fn show(app:&AppHandle) {
    if let Some(window)=app.get_webview_window("main"){
        let _=window.show();
        let _=window.unminimize();
        let _=window.set_focus();
        app.state::<Host>().send(json!({"phase":"visible"}));
    }
}

fn hide(window:&WebviewWindow)->tauri::Result<()> {
    window.hide()?;
    window.state::<Host>().send(json!({"phase":"hidden"}));
    Ok(())
}

/// The Wiki key: bring DL forward on the wiki, or put it away when it already has focus.
fn toggle_wiki(app:&AppHandle) {
    let Some(window)=app.get_webview_window("main") else {return};
    if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) {let _=window.minimize();}
    else {show(app);app.state::<Host>().send(json!({"phase":"Wiki","wiki":true}));}
}

fn operate(window:&WebviewWindow,action:WindowAction)->tauri::Result<()> {
    match action {
        WindowAction::Minimize=>window.minimize(),
        WindowAction::Maximize if window.is_maximized()?=>window.unmaximize(),
        WindowAction::Maximize=>window.maximize(),
        WindowAction::Drag=>window.start_dragging(),
        WindowAction::Tray=>hide(window),
        WindowAction::Quit=>window.close(),
    }
}

#[tauri::command]
fn subscribe(window:WebviewWindow,events:Channel<Value>)->Result<(),String>{
    authorize(&window)?;
    *window.state::<Host>().events.lock().unwrap()=Some(events);
    Ok(())
}

#[tauri::command]
async fn rpc(window:WebviewWindow,request:Request)->Result<Value,String>{
    authorize(&window)?;
    let app=window.app_handle().clone();
    let host=app.state::<Host>();
    match request {
        Request::Window(action)=>{
            operate(&window,action).map_err(|e|e.to_string())?;
            return Ok(Value::Null)
        }
        Request::Direct=>return Ok(json!(host.direct.swap(false,Ordering::AcqRel))),
        _=>{}
    }
    tauri::async_runtime::spawn_blocking(move||{
        let launcher=app.state::<Host>().launcher()?;
        let emit:Emit=Arc::new(move|event|{
            let ended=event["ended"]==true;
            app.state::<Host>().send(event);
            if ended && !window.is_visible().unwrap_or(true){show(&app)}
        });
        launcher.request(request,emit).map_err(|e|format!("{e:#}"))
    }).await.map_err(|e|e.to_string())?
}

/// True only for one exact argument after the program name.
fn only(mut args:impl Iterator<Item=String>,argument:&str)->bool {
    args.next().is_some() && args.next().as_deref()==Some(argument) && args.next().is_none()
}
fn wants_launch(args:impl Iterator<Item=String>)->bool {only(args,"--launch")}
/// Lets a desktop shortcut act as the wiki key, because Wayland has no key DL could register.
fn wants_wiki(args:impl Iterator<Item=String>)->bool {cfg!(target_os="linux") && only(args,"--wiki")}

fn main() {
    dl_desktop::finish_update();
    // WebKitGTK can show an empty window with the proprietary NVIDIA driver.
    #[cfg(target_os="linux")]
    if std::path::Path::new("/proc/driver/nvidia/version").exists() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // No other thread runs yet.
        unsafe {std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER","1")}
    }
    tauri::Builder::default()
    .plugin(tauri_plugin_single_instance::init(|app,args,_|{
        if wants_wiki(args.iter().cloned()) {toggle_wiki(app);return}
        show(app);
        if wants_launch(args.into_iter()) {
            let host=app.state::<Host>();
            if host.events.lock().unwrap().is_none(){host.direct.store(true,Ordering::Release)}
            else {host.send(json!({"phase":"Shortcut","auto":true}))}
        }
    }))
    .manage(Host{direct:AtomicBool::new(wants_launch(std::env::args())),events:Mutex::new(None),service:Mutex::new(None)})
    .invoke_handler(tauri::generate_handler![subscribe,rpc])
    .setup(|app|{
        let handle=app.handle().clone();
        dl_desktop::on_hotkey(move||toggle_wiki(&handle));
        let menu=MenuBuilder::new(app).text("show","Open DL").text("play","Launch Deepwoken")
            .separator().text("quit","Exit DL").build()?;
        TrayIconBuilder::with_id("dl")
            .icon(app.default_window_icon().expect("DL app icon").clone())
            .tooltip("DL · Deepwoken Launcher").menu(&menu).show_menu_on_left_click(false)
            .on_menu_event(|app,event|{
                match event.id().as_ref(){
                    "show"=>show(app),
                    "play"=>{show(app);app.state::<Host>().send(json!({"phase":"Shortcut","auto":true}))},
                    "quit"=>if let Some(window)=app.get_webview_window("main"){let _=window.close();},
                    _=>{}
                }
            })
            .on_tray_icon_event(|icon,event|{
                if matches!(event,TrayIconEvent::Click{button:MouseButton::Left,button_state:MouseButtonState::Up,..}){
                    show(icon.app_handle());
                }
            }).build(app)?;
        WebviewWindowBuilder::from_config(app,&app.config().app.windows[0])?
            .on_navigation(local)
            .on_new_window(|_,_|NewWindowResponse::Deny)
            .build()?;
        Ok(())
    })
    .on_window_event(|window,event|{
        let host=window.state::<Host>();
        match event {
            WindowEvent::CloseRequested{api,..} if host.busy()=>{
                api.prevent_close();
                show(window.app_handle());
                host.send(json!({"phase":"Busy","error":"Wait for the current operation to finish or cancel it before closing DL."}));
            }
            WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false)=>{
                if host.service.lock().unwrap().as_ref().is_some_and(|s|s.tray()){
                    if let Some(webview)=window.get_webview_window("main"){let _=hide(&webview);}
                }
            }
            _=>{}
        }
    })
    .run(tauri::generate_context!()).expect("Could not start DL");
}

#[test]
fn window_origin_and_shortcut_are_fixed(){
    let page=if cfg!(target_os="linux"){"tauri://localhost"}else{"http://tauri.localhost/"};
    assert!(local(&page.parse().unwrap()));
    for other in ["https://localhost/","tauri://localhost.invalid/","tauri://localhost/other"]{assert!(!local(&other.parse().unwrap()))}
    assert!(!wants_wiki(["DL","--wiki","x"].into_iter().map(String::from)));
    assert!(!local(&"https://tauri.localhost.invalid/".parse().unwrap()));
    assert!(wants_launch(["DL.exe","--launch"].into_iter().map(String::from)));
    assert!(!wants_launch(["DL.exe","--launch","--url"].into_iter().map(String::from)));
}
