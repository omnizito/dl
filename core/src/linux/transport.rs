//! Linux transport over rustls with the system's trusted certificates. Redirects stay off and
//! only the fixed hosts are reachable. The usual proxy variables are respected.
use crate::network::Host;
use anyhow::{Context,Result,ensure};
use std::{io::Read,sync::OnceLock,time::Duration};
use ureq::{Agent,Body,http::Response,tls::{RootCerts,TlsConfig}};

fn agent()->&'static Agent{
    static AGENT:OnceLock<Agent>=OnceLock::new();
    AGENT.get_or_init(||Agent::config_builder()
        .https_only(true).max_redirects(0).max_redirects_will_error(false).http_status_as_error(false)
        .user_agent(concat!("DL/",env!("CARGO_PKG_VERSION")," Linux"))
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .timeout_resolve(Some(Duration::from_secs(8))).timeout_connect(Some(Duration::from_secs(10)))
        .timeout_send_request(Some(Duration::from_secs(15))).timeout_recv_response(Some(Duration::from_secs(20)))
        .build().new_agent())
}
fn send(host:Host,path:&str,headers:&str)->Result<Response<Body>>{
    ensure!(path.starts_with('/') && !path.contains(['\r','\n','\0',' ']),"Invalid request path");
    let mut request=agent().get(format!("https://{}{path}",host.name()));
    for line in headers.split("\r\n").filter(|l|!l.is_empty()){
        let (name,value)=line.split_once(": ").context("Invalid request headers")?;
        request=request.header(name,value);
    }
    request.call().context("Connection failed. Check your internet connection.")
}
pub fn stream(host:Host,path:&str,consume:impl FnMut(&[u8])->Result<()>)->Result<()>{stream_with(host,path,"",consume)}
/// GET with extra request headers, such as Accept for the GitHub API.
pub fn stream_with(host:Host,path:&str,headers:&str,mut consume:impl FnMut(&[u8])->Result<()>)->Result<()>{
    let response=send(host,path,headers)?;
    let status=response.status().as_u16();
    ensure!(status==200,"{} returned HTTP {status}",host.name());
    let mut body=response.into_body().into_reader();
    let mut buf=vec![0u8;128*1024];
    loop{
        let n=body.read(&mut buf)?;
        if n==0{return Ok(())}
        consume(&buf[..n])?;
    }
}
/// Return the Location of a redirect response without following it.
pub fn location(host:Host,path:&str,headers:&str)->Result<String>{
    let response=send(host,path,headers)?;
    let status=response.status().as_u16();
    ensure!(matches!(status,301|302|303|307|308),"{} returned HTTP {status}",host.name());
    let value=response.headers().get("location").and_then(|v|v.to_str().ok()).context("Unexpected download location")?;
    ensure!(!value.contains(['\r','\n','\0',' ']),"Unexpected download location");
    Ok(value.to_owned())
}
