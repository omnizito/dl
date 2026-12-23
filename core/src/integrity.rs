use anyhow::{Result,ensure};
use std::{collections::BTreeMap,fs::{self,File},io::Read,path::Path,sync::atomic::AtomicBool,ptr::{null,null_mut}};
use windows_sys::Win32::Security::{Cryptography::*,WinTrust::*};
use crate::{storage::*,install::check_cancel};

struct Hash(BCRYPT_HASH_HANDLE);
impl Drop for Hash{fn drop(&mut self){unsafe{BCryptDestroyHash(self.0);}}}
pub fn digest(p:&Path,md5:bool,cancel:&AtomicBool)->Result<String>{
    safe(p)?;let mut f=File::open(p)?;
    let mut raw=null_mut();
    let alg=if md5{BCRYPT_MD5_ALG_HANDLE}else{BCRYPT_SHA256_ALG_HANDLE};
    ensure!(unsafe{BCryptCreateHash(alg,&mut raw,null_mut(),0,null(),0,0)}==0,"Windows could not create a digest");
    let hash=Hash(raw);
    let mut buf=vec![0;128*1024];
    loop{
        check_cancel(cancel)?;let n=f.read(&mut buf)?;if n==0{break}
        ensure!(unsafe{BCryptHashData(hash.0,buf.as_ptr(),n as u32,0)}==0,"Digest failed");
    }
    let mut sum=vec![0;if md5{16}else{32}];
    ensure!(unsafe{BCryptFinishHash(hash.0,sum.as_mut_ptr(),sum.len() as u32,0)}==0,"Digest failed");
    Ok(sum.iter().map(|b|format!("{b:02x}")).collect())
}
pub fn sha256(p:&Path,cancel:&AtomicBool)->Result<String>{digest(p,false,cancel)}
pub fn publisher(exe:&Path)->Result<()>{
    safe(exe)?;let name=wide(exe);
    let mut file=WINTRUST_FILE_INFO{cbStruct:size_of::<WINTRUST_FILE_INFO>() as _,pcwszFilePath:name.as_ptr(),..Default::default()};
    let mut data=WINTRUST_DATA{cbStruct:size_of::<WINTRUST_DATA>() as _,dwUIChoice:WTD_UI_NONE,
        dwUnionChoice:WTD_CHOICE_FILE,Anonymous:WINTRUST_DATA_0{pFile:&mut file},dwStateAction:WTD_STATEACTION_VERIFY,
        dwProvFlags:WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT,..Default::default()};
    let mut action=WINTRUST_ACTION_GENERIC_VERIFY_V2;
    unsafe {
        let result=WinVerifyTrust(null_mut(),&mut action,(&raw mut data).cast());
        let mut subject=[0u16;256];
        if result==0&&!data.hWVTStateData.is_null(){
            let provider=WTHelperProvDataFromStateData(data.hWVTStateData);
            if !provider.is_null(){
                let signer=WTHelperGetProvSignerFromChain(provider,0,0,0);
                if !signer.is_null(){
                    let cert=WTHelperGetProvCertFromChain(signer,0);
                    if !cert.is_null() && !(*cert).pCert.is_null(){
                        CertGetNameStringW((*cert).pCert,CERT_NAME_SIMPLE_DISPLAY_TYPE,0,null(),subject.as_mut_ptr(),subject.len() as _);
                    }
                }
            }
        }
        data.dwStateAction=WTD_STATEACTION_CLOSE;
        WinVerifyTrust(null_mut(),&mut action,(&raw mut data).cast());
        let publisher=String::from_utf16_lossy(&subject);
        ensure!(result==0 && publisher.trim_end_matches('\0').eq_ignore_ascii_case("Roblox Corporation"),"Windows could not verify the Roblox Corporation signature ({result:#x}). Check connectivity or repair.");
    }
    Ok(())
}
pub fn inventory(base:&Path,cancel:&AtomicBool)->Result<BTreeMap<String,String>>{
    let mut out=BTreeMap::new();let mut queue=vec![base.to_owned()];
    while let Some(dir)=queue.pop(){
        safe(&dir)?;
        for entry in fs::read_dir(dir)?{
            check_cancel(cancel)?;
            let p=entry?.path();safe(&p)?;
            let rel=p.strip_prefix(base)?.to_string_lossy().replace('\\',"/");
            if rel==".dl-files.json"||rel.eq_ignore_ascii_case("ClientSettings/ClientAppSettings.json"){continue}
            if p.is_dir(){queue.push(p)}else{out.insert(rel,digest(&p,false,cancel)?);}
        }
    }
    Ok(out)
}
