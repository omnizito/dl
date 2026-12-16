//! Only single-disk ZIP32, stored or deflate, with a matching central directory.
//! All output is new regular files in a private staging tree.
use anyhow::{ensure,Context,Result};
use flate2::read::DeflateDecoder;
use std::{fs::File,io::{Read,Seek,SeekFrom,Write,BufReader},path::Path,sync::atomic::AtomicBool};
use crate::{storage::*,install::check_cancel};

fn u16at(b:&[u8],i:usize)->usize{u16::from_le_bytes([b[i],b[i+1]]) as _}
fn u32at(b:&[u8],i:usize)->u32{u32::from_le_bytes(b[i..i+4].try_into().unwrap())}
pub fn valid(name:&str)->bool{
    name.len()<=700 && !name.is_empty() && name.split('/').all(|c|{
        !c.is_empty() && !c.ends_with(['.',' ']) && !c.contains([':', '\\','*','?','"','<','>','|']) && !c.chars().any(char::is_control) &&
        !matches!(c.split('.').next().unwrap_or("").trim().to_uppercase().as_str(),
        "CON"|"PRN"|"AUX"|"NUL"|"COM1"|"COM2"|"COM3"|"COM4"|"COM5"|"COM6"|"COM7"|"COM8"|"COM9"|"LPT1"|"LPT2"|"LPT3"|"LPT4"|"LPT5"|"LPT6"|"LPT7"|"LPT8"|"LPT9")
    })
}
// Production ZIPs use "\" and "\subdir\" as zero-length directory markers.
// Only those markers get this normalization. Files must always be relative.
fn entry_path(name:&str,size:u64)->Result<&str> {
    let rel=if let Some(dir)=name.strip_suffix('/') {
        ensure!(size==0,"Invalid folder entry");
        if name=="/" { return Ok("") }
        dir.strip_prefix('/').unwrap_or(dir)
    }else{name};
    ensure!(valid(rel),"Unsafe archive entry");
    Ok(rel)
}
#[test]
fn directory_markers_do_not_allow_absolute_files() {
    assert_eq!(entry_path("/",0).unwrap(),"");
    assert_eq!(entry_path("/scripts/sub/",0).unwrap(),"scripts/sub");
    for (name,size) in [("/file",0),("/../x/",0),("//share/x/",0),("/x/",1),("C:/x/",0),("",0)] {
        assert!(entry_path(name,size).is_err());
    }
}
pub fn unpack(archive:&Path,dest:&Path,limit:u64,cancel:&AtomicBool)->Result<()>{
    safe(archive)?;mkdir(dest)?;
    let mut input=BufReader::new(File::open(archive)?);
    let len=input.seek(SeekFrom::End(0))?;ensure!(len>=22,"Truncated ZIP");
    let mut tail=vec![0u8;len.min(65557) as usize];
    input.seek(SeekFrom::End(-(tail.len() as i64)))?;input.read_exact(&mut tail)?;
    let offset=tail.windows(4).rposition(|w|w==b"PK\x05\x06").context("Missing ZIP directory")?;
    let end=&tail[offset..];ensure!(end.len()>=22 && u32at(end,4)==0 && u16at(end,8)==u16at(end,10) && end.len()==22+u16at(end,20),"Invalid ZIP end");
    let count=u16at(end,10);
    let central=u32at(end,16) as u64;
    ensure!(central+u32at(end,12) as u64==len-end.len() as u64&&count<65535,"Invalid ZIP bounds");
    input.seek(SeekFrom::Start(central))?;
    let mut total=0u64;let mut buf=vec![0;65536];
    for _ in 0..count{
        check_cancel(cancel)?;
        let mut cd=[0u8;46];input.read_exact(&mut cd)?;
        ensure!(&cd[..4]==b"PK\x01\x02" && u16at(&cd,8)&1==0 && u32at(&cd,38)>>28!=10,"Invalid or encrypted ZIP entry");
        let method=u16at(&cd,10);let compressed=u32at(&cd,20) as u64;let size=u32at(&cd,24) as u64;
        total+=size;ensure!(total<=limit && matches!(method,0|8),"Invalid archive size or compression");
        let mut raw=vec![0;u16at(&cd,28)];input.read_exact(&mut raw)?;
        let name=std::str::from_utf8(&raw)?.replace('\\',"/");
        let rel=entry_path(&name,size)?;
        let p=dest.join(rel);
        let resume=input.stream_position()?+(u16at(&cd,30)+u16at(&cd,32)) as u64;
        if name.ends_with('/'){mkdir(&p)?;}
        else{
            mkdir(p.parent().context("Invalid path")?)?;
            input.seek(SeekFrom::Start(u32at(&cd,42) as u64))?;
            let mut local=[0u8;30];input.read_exact(&mut local)?;
            ensure!(&local[..4]==b"PK\x03\x04"&&u16at(&local,8)==method&&u16at(&local,26)==raw.len(),"ZIP header mismatch");
            let mut other=vec![0;raw.len()];input.read_exact(&mut other)?;
            ensure!(other==raw && input.seek(SeekFrom::Current(u16at(&local,28) as i64))?+compressed<=central,"Invalid local ZIP record");
            let mut output=File::create_new(&p)?;
            let slice=(&mut input).take(compressed);
            let mut stream:Box<dyn Read+'_>=if method==0{Box::new(slice)}else{Box::new(DeflateDecoder::new(slice))};
            let mut crc=crc32fast::Hasher::new();let mut written=0u64;
            loop{
                check_cancel(cancel)?;let n=stream.read(&mut buf)?;if n==0{break}
                written+=n as u64;ensure!(written<=size,"ZIP expansion limit reached");
                crc.update(&buf[..n]);output.write_all(&buf[..n])?;
            }
            ensure!(written==size&&crc.finalize()==u32at(&cd,16),"ZIP checksum failed");
        }
        input.seek(SeekFrom::Start(resume))?;
    }
    ensure!(input.stream_position()?==len-end.len() as u64,"ZIP directory length does not match its entries");
    ensure!(total==limit,"Package size does not match the production manifest");Ok(())
}
