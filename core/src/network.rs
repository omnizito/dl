use windows_sys::Win32::Networking::WinHttp::*;
use std::{ffi::c_void,ptr::{null,null_mut},io};
use crate::storage::wide;
use anyhow::{Result,ensure,Context};
#[derive(Clone,Copy)]
pub enum Host{Version,Packages,Forum,GitHub,ReleaseAssets,Objects,Wiki,Games,Regions,Location}
impl Host {
    fn name(self)->&'static str{match self{
        Self::Version=>"clientsettingscdn.roblox.com",Self::Packages=>"setup.rbxcdn.com",Self::Forum=>"devforum.roblox.com",
        Self::GitHub=>"api.github.com",Self::ReleaseAssets=>"release-assets.githubusercontent.com",Self::Objects=>"objects.githubusercontent.com",
        Self::Wiki=>"deepwoken.fandom.com",
        Self::Games=>"games.roblox.com",Self::Regions=>"apis.rovalra.com",Self::Location=>"ipinfo.io"
    }}
    /// GitHub serves release files from a signed URL on one of these hosts. No other redirect target is accepted.
    pub fn asset_location(url:&str)->Result<(Self,String)>{
        let rest=url.strip_prefix("https://").context("Unexpected download location")?;
        let (host,path)=rest.split_once('/').context("Unexpected download location")?;
        let host=[Self::ReleaseAssets,Self::Objects].into_iter().find(|h|h.name()==host).context("Unexpected download host")?;
        Ok((host,format!("/{path}")))
    }
}
struct Handle(*mut c_void);
impl Handle{
    fn new(raw:*mut c_void)->Result<Self>{if raw.is_null(){return Err(io::Error::last_os_error().into())}Ok(Self(raw))}
}
impl Drop for Handle{fn drop(&mut self){unsafe {WinHttpCloseHandle(self.0);}}}
fn ok(r:i32)->Result<()>{if r==0{Err(io::Error::last_os_error().into())}else{Ok(())}}
pub fn stream(host:Host,path:&str,consume:impl FnMut(&[u8])->Result<()>)->Result<()> {
    send(host,path,"",|request|read(request,host,consume)).map(|_|())
}
/// GET with extra request headers, such as Accept for the GitHub API.
pub fn stream_with(host:Host,path:&str,headers:&str,consume:impl FnMut(&[u8])->Result<()>)->Result<()> {
    send(host,path,headers,|request|read(request,host,consume)).map(|_|())
}
/// Return the Location of a redirect response without following it.
pub fn location(host:Host,path:&str,headers:&str)->Result<String> {
    send(host,path,headers,|request|unsafe{
        let status=status(request)?;
        ensure!(matches!(status,301|302|303|307|308),"{} returned HTTP {status}",host.name());
        let mut buf=vec![0u16;8192];
        let mut size=(buf.len()*2) as u32;
        ok(WinHttpQueryHeaders(request,WINHTTP_QUERY_LOCATION,null(),buf.as_mut_ptr().cast(),&mut size,null_mut()))?;
        let value=String::from_utf16(&buf[..size as usize/2])?;
        ensure!(!value.contains(['\r','\n','\0',' ']),"Unexpected download location");
        Ok(value)
    })
}
unsafe fn status(request:*mut c_void)->Result<u32>{
    let mut status=0u32;
    ok(unsafe{WinHttpQueryHeaders(request,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,null(),(&raw mut status).cast(),&mut 4,null_mut())})?;
    Ok(status)
}
fn read(request:*mut c_void,host:Host,mut consume:impl FnMut(&[u8])->Result<()>)->Result<()>{
    unsafe{
        let status=status(request)?;
        ensure!(status==200,"{} returned HTTP {status}",host.name());
        let mut buf=vec![0u8;128*1024];
        loop {
            let mut n=0;
            ok(WinHttpReadData(request,buf.as_mut_ptr().cast(),buf.len() as u32,&mut n))?;
            if n==0{break}consume(&buf[..n as usize])?;
        }
    }
    Ok(())
}
fn send<T>(host:Host,path:&str,headers:&str,handle:impl FnOnce(*mut c_void)->Result<T>)->Result<T> {
    ensure!(path.starts_with('/') && !path.contains(['\r','\n','\0',' ']),"Invalid request path");
    ensure!(!headers.contains('\0'),"Invalid request headers");
    unsafe {
        let session=Handle::new(WinHttpOpen(wide(concat!("DL/",env!("CARGO_PKG_VERSION")," Windows")).as_ptr(),WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,null(),null(),0))?;
        ok(WinHttpSetTimeouts(session.0,8000,10000,15000,20000))?;
        let conn=Handle::new(WinHttpConnect(session.0,wide(host.name()).as_ptr(),443,0))?;
        let request=Handle::new(WinHttpOpenRequest(conn.0,wide("GET").as_ptr(),wide(path).as_ptr(),null(),null(),null(),WINHTTP_FLAG_SECURE))?;
        let policy=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        ok(WinHttpSetOption(request.0,WINHTTP_OPTION_REDIRECT_POLICY,(&raw const policy).cast(),4))?;
        let extra=wide(headers);
        let (ptr,len)=if headers.is_empty(){(null(),0)}else{(extra.as_ptr(),u32::MAX)};
        ok(WinHttpSendRequest(request.0,ptr,len,null(),0,0,0)).context("Connection failed. Check your internet connection.")?;
        ok(WinHttpReceiveResponse(request.0,null_mut()))?;
        handle(request.0)
    }
}
pub fn small(host:Host,path:&str)->Result<Vec<u8>>{
    let mut bytes=Vec::new();
    stream(host,path,|chunk|{ensure!(bytes.len()+chunk.len()<=2_000_000,"Unexpected response size");bytes.extend_from_slice(chunk);Ok(())})?;
    Ok(bytes)
}
