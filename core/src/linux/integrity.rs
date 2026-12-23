use anyhow::Result;
use sha2::{Digest,Sha256};
use std::{fs::File,io::Read,path::Path,sync::atomic::AtomicBool};
use crate::{storage::safe,install::check_cancel};

pub fn sha256(p:&Path,cancel:&AtomicBool)->Result<String>{
    safe(p)?;
    let mut file=File::open(p)?;
    let mut hash=Sha256::new();
    let mut buf=vec![0;128*1024];
    loop{
        check_cancel(cancel)?;
        let n=file.read(&mut buf)?;
        if n==0{break}
        hash.update(&buf[..n]);
    }
    Ok(hash.finalize().iter().map(|b|format!("{b:02x}")).collect())
}
