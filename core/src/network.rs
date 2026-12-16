use windows_sys::Win32::Networking::WinHttp::*;
use std::{ffi::c_void,ptr::{null,null_mut},io};
use crate::storage::wide;
use anyhow::{Result,ensure,Context};
#[derive(Clone,Copy)]
pub enum Host{Version,Packages,Forum}
impl Host {
    fn name(self)->&'static str{match self{
        Self::Version=>"clientsettingscdn.roblox.com",Self::Packages=>"setup.rbxcdn.com",Self::Forum=>"devforum.roblox.com"
    }}
}
struct Handle(*mut c_void);
impl Handle{
    fn new(raw:*mut c_void)->Result<Self>{if raw.is_null(){return Err(io::Error::last_os_error().into())}Ok(Self(raw))}
}
impl Drop for Handle{fn drop(&mut self){unsafe {WinHttpCloseHandle(self.0);}}}
fn ok(r:i32)->Result<()>{if r==0{Err(io::Error::last_os_error().into())}else{Ok(())}}
pub fn stream(host:Host,path:&str,mut consume:impl FnMut(&[u8])->Result<()>)->Result<()> {
    ensure!(path.starts_with('/') && !path.contains(['\r','\n','\0']),"Invalid request path");
    unsafe {
        let session=Handle::new(WinHttpOpen(wide(concat!("DL/",env!("CARGO_PKG_VERSION")," Windows")).as_ptr(),WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,null(),null(),0))?;
        ok(WinHttpSetTimeouts(session.0,8000,10000,15000,20000))?;
        let conn=Handle::new(WinHttpConnect(session.0,wide(host.name()).as_ptr(),443,0))?;
        let request=Handle::new(WinHttpOpenRequest(conn.0,wide("GET").as_ptr(),wide(path).as_ptr(),null(),null(),null(),WINHTTP_FLAG_SECURE))?;
        let policy=WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        ok(WinHttpSetOption(request.0,WINHTTP_OPTION_REDIRECT_POLICY,(&raw const policy).cast(),4))?;
        ok(WinHttpSendRequest(request.0,null(),0,null(),0,0,0)).context("Connection failed. Check your internet connection.")?;
        ok(WinHttpReceiveResponse(request.0,null_mut()))?;
        let mut status=0u32;
        ok(WinHttpQueryHeaders(request.0,WINHTTP_QUERY_STATUS_CODE|WINHTTP_QUERY_FLAG_NUMBER,null(),(&raw mut status).cast(),&mut 4,null_mut()))?;
        ensure!(status==200,"{} returned HTTP {status}",host.name());
        let mut buf=vec![0u8;128*1024];
        loop {
            let mut n=0;
            ok(WinHttpReadData(request.0,buf.as_mut_ptr().cast(),buf.len() as u32,&mut n))?;
            if n==0{break}consume(&buf[..n as usize])?;
        }
    }
    Ok(())
}
pub fn small(host:Host,path:&str)->Result<Vec<u8>>{
    let mut bytes=Vec::new();
    stream(host,path,|chunk|{ensure!(bytes.len()+chunk.len()<=2_000_000,"Unexpected response size");bytes.extend_from_slice(chunk);Ok(())})?;
    Ok(bytes)
}
