//! Read-only access to the community Deepwoken Wiki through its public MediaWiki API.
//! The host is fixed and callers supply only a search term or a page title.
use crate::network::{self,Host};
use anyhow::{Context,Result,ensure};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize,Debug,PartialEq)]
pub struct Hit {pub title:String,pub snippet:String}
#[derive(Serialize,Debug,PartialEq)]
pub struct Page {pub title:String,pub html:String}

pub(crate) fn encode(text:&str)->String{
    text.bytes().map(|b|if b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'|b'~'){(b as char).to_string()}else{format!("%{b:02X}")}).collect()
}
fn term(text:&str)->Result<&str>{
    let text=text.trim();
    ensure!(!text.is_empty() && text.chars().count()<=100 && !text.chars().any(char::is_control),"Enter a search of up to 100 characters");
    Ok(text)
}
fn title(text:&str)->Result<&str>{
    let text=text.trim();
    ensure!(!text.is_empty() && text.len()<=255 && !text.chars().any(|c|c.is_control()||"#<>[]{}|".contains(c)),"Invalid wiki page title");
    Ok(text)
}
/// The public address of a page, for opening it in the browser.
pub fn address(page:&str)->Result<String>{Ok(format!("https://deepwoken.fandom.com/wiki/{}",encode(&title(page)?.replace(' ',"_"))))}

fn hits(json:&Value)->Result<Vec<Hit>>{
    let list=json.pointer("/query/search").and_then(Value::as_array).context("The wiki returned an unexpected response")?;
    Ok(list.iter().filter_map(|v|Some(Hit{title:v["title"].as_str()?.into(),snippet:v["snippet"].as_str().unwrap_or("").into()})).collect())
}
fn article(json:&Value)->Result<Page>{
    if let Some(code)=json.pointer("/error/code").and_then(Value::as_str){
        ensure!(code!="missingtitle","This page does not exist on the wiki");
        anyhow::bail!("The wiki could not open this page");
    }
    let text=|p|json.pointer(p).and_then(Value::as_str).map(String::from).context("The wiki returned an unexpected response");
    Ok(Page{title:text("/parse/title")?,html:text("/parse/text")?})
}
fn get(query:&str)->Result<Value>{
    let bytes=network::small(Host::Wiki,&format!("/api.php?format=json&formatversion=2&{query}")).context("The Deepwoken Wiki is unavailable")?;
    serde_json::from_slice(&bytes).context("The wiki returned an unexpected response")
}
pub fn search(query:&str)->Result<Vec<Hit>>{
    hits(&get(&format!("action=query&list=search&srlimit=20&srsearch={}",encode(term(query)?)))?)
}
pub fn page(name:&str)->Result<Page>{
    article(&get(&format!("action=parse&prop=text&redirects=1&disabletoc=1&disableeditsection=1&page={}",encode(title(name)?)))?)
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn requests_are_encoded_and_bounded(){
        assert_eq!(encode("Ice & snow/é"),"Ice%20%26%20snow%2F%C3%A9");
        assert_eq!(address("Lost Celtor").unwrap(),"https://deepwoken.fandom.com/wiki/Lost_Celtor");
        assert!(address("../x?y").unwrap().ends_with("/wiki/..%2Fx%3Fy"));
        for bad in [""," ","a|b","a#b","<x>","a\nb"]{assert!(title(bad).is_err(),"{bad}")}
        assert!(term("").is_err());
        assert!(term(&"x".repeat(101)).is_err());
    }
    #[test]
    fn responses_are_read(){
        let found=hits(&json!({"query":{"search":[{"title":"A","snippet":"b"},{"bad":1}]}})).unwrap();
        assert_eq!(found,[Hit{title:"A".into(),snippet:"b".into()}]);
        assert!(hits(&json!({})).is_err());
        assert_eq!(article(&json!({"parse":{"title":"A","text":"<p>x</p>"}})).unwrap().html,"<p>x</p>");
        assert!(article(&json!({"error":{"code":"missingtitle"}})).unwrap_err().to_string().contains("does not exist"));
    }
}
