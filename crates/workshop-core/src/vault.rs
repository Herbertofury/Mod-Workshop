//! Content-addressed original and derivative store. Originals are never overwritten by this API.
//! The caller owns source permissions; no automatic sharing, conversion or license inference.
use crate::profile::Profile;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs::{self, File}, io::{self, Read, Write}, path::{Path, PathBuf}};
use tempfile::NamedTempFile;

fn invalid(message: impl Into<String>) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, message.into()) }
fn valid_hash(hash: &str) -> bool { hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) }
fn digest_reader(mut input: impl Read, mut output: impl Write) -> io::Result<(String,u64)> {
    let mut h = Sha256::new(); let mut n = 0u64; let mut buf = vec![0u8; 128 * 1024];
    loop { let count = input.read(&mut buf)?; if count == 0 { break; } h.update(&buf[..count]); output.write_all(&buf[..count])?; n = n.checked_add(count as u64).ok_or_else(||invalid("asset too large"))?; }
    Ok((format!("{:x}", h.finalize()), n))
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Object { pub sha256: String, pub bytes: u64 }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Original { pub schema: u32, pub object: Object, pub name: String, pub origin: String, pub rights: String }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Variant { pub schema: u32, pub original_id: String, pub source_sha256: String, pub object: Object, pub target: Profile, pub target_version: String, pub recipe: String, pub quality_changes: String }
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Receipt<T> { pub id: String, pub record: T }
#[derive(Clone, Debug)]
pub struct Vault { root: PathBuf }
impl Vault {
    pub fn open(root: impl Into<PathBuf>) -> io::Result<Self> { let root=root.into(); for d in ["objects", "originals", "variants"] { fs::create_dir_all(root.join(d))?; } Ok(Self{root}) }
    fn object_path(&self, hash: &str) -> io::Result<PathBuf> { if !valid_hash(hash){return Err(invalid("invalid SHA-256"))} Ok(self.root.join("objects").join(hash)) }
    fn record_path(&self, kind: &str, id: &str) -> io::Result<PathBuf> { if !valid_hash(id){return Err(invalid("invalid record ID"))} Ok(self.root.join(kind).join(format!("{id}.json"))) }
    fn put(&self, input: impl Read) -> io::Result<Object> {
        let mut temp = NamedTempFile::new_in(self.root.join("objects"))?;
        let (sha256,bytes) = digest_reader(input,temp.as_file_mut())?; temp.as_file().sync_all()?;
        let obj=Object{sha256,bytes}; let dest=self.object_path(&obj.sha256)?;
        match temp.persist_noclobber(&dest) { Ok(_) => {}, Err(e) if e.error.kind()==io::ErrorKind::AlreadyExists => { self.verify_object(&obj)?; }, Err(e)=>return Err(e.error) }
        Ok(obj)
    }
    fn store_record<T:Serialize>(&self, kind:&str, record:T)->io::Result<Receipt<T>> {
        let data=serde_json::to_vec(&record).map_err(|e|invalid(e.to_string()))?;
        let id=format!("{:x}",Sha256::digest(&data)); let dest=self.record_path(kind,&id)?;
        let mut temp=NamedTempFile::new_in(self.root.join(kind))?; temp.write_all(&data)?; temp.as_file().sync_all()?;
        match temp.persist_noclobber(&dest) { Ok(_) => {}, Err(e) if e.error.kind()==io::ErrorKind::AlreadyExists => { if fs::read(&dest)?!=data{return Err(invalid("record content mismatch"))} }, Err(e)=>return Err(e.error) }
        Ok(Receipt{id,record})
    }
    fn load_record<T:serde::de::DeserializeOwned>(&self,kind:&str,id:&str)->io::Result<T>{
        let data=fs::read(self.record_path(kind,id)?)?; if format!("{:x}",Sha256::digest(&data))!=id{return Err(invalid("record integrity mismatch"))}
        serde_json::from_slice(&data).map_err(|e|invalid(e.to_string()))
    }
    pub fn import(&self, path:&Path, origin:String, rights:String)->io::Result<Receipt<Original>> {
        if origin.trim().is_empty()||rights.trim().is_empty(){return Err(invalid("explicit origin and rights status required"))}
        let name=path.file_name().and_then(|n|n.to_str()).ok_or_else(||invalid("asset name is not valid UTF-8"))?.to_owned();
        let input=File::open(path)?; if !input.metadata()?.is_file(){return Err(invalid("asset is not a regular file"))}
        let object=self.put(input)?; self.store_record("originals",Original{schema:1,object,name,origin,rights})
    }
    pub fn original(&self,id:&str)->io::Result<Original>{let r:Original=self.load_record("originals",id)?;if r.schema!=1{return Err(invalid("unsupported original schema"))}Ok(r)}
    pub fn variant(&self,id:&str)->io::Result<Variant>{let r:Variant=self.load_record("variants",id)?;if r.schema!=1{return Err(invalid("unsupported variant schema"))}Ok(r)}
    pub fn attach_variant(&self, original_id:&str, path:&Path, target:Profile, target_version:String, recipe:String, quality_changes:String)->io::Result<Receipt<Variant>>{
        if [&target_version,&recipe,&quality_changes].iter().any(|s|s.trim().is_empty()){return Err(invalid("target version, recipe and quality changes are required"))}
        let orig=self.original(original_id)?; self.verify_object(&orig.object)?;
        let input=File::open(path)?;if !input.metadata()?.is_file(){return Err(invalid("variant is not a regular file"))}
        let object=self.put(input)?;
        self.store_record("variants",Variant{schema:1,original_id:original_id.into(),source_sha256:orig.object.sha256,object,target,target_version,recipe,quality_changes})
    }
    pub fn verify_object(&self,obj:&Object)->io::Result<()> {
        let (hash,n)=digest_reader(File::open(self.object_path(&obj.sha256)?)?,io::sink())?;
        if hash!=obj.sha256||n!=obj.bytes { return Err(invalid("asset bytes failed integrity check")) } Ok(())
    }
    pub fn verify_original(&self,id:&str)->io::Result<Original>{let r=self.original(id)?; self.verify_object(&r.object)?; Ok(r)}
    pub fn verify_variant(&self,id:&str)->io::Result<Variant>{let r=self.variant(id)?;let o=self.verify_original(&r.original_id)?;if o.object.sha256!=r.source_sha256{return Err(invalid("variant lineage mismatch"))}self.verify_object(&r.object)?;Ok(r)}
    pub fn restore_original(&self,id:&str,destination:&Path)->io::Result<()> {
        let orig=self.original(id)?; let parent=destination.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let mut temp=NamedTempFile::new_in(parent)?;let (hash,n)=digest_reader(File::open(self.object_path(&orig.object.sha256)?)?,temp.as_file_mut())?;
        if hash!=orig.object.sha256||n!=orig.object.bytes{return Err(invalid("restoration integrity mismatch"))}temp.as_file().sync_all()?;
        temp.persist_noclobber(destination).map_err(|e|e.error)?; Ok(())
    }
    pub fn list_originals(&self)->io::Result<Vec<Receipt<Original>>>{
        let mut records=Vec::new();for entry in fs::read_dir(self.root.join("originals"))?{let p=entry?.path();if p.extension().and_then(|s|s.to_str())!=Some("json"){continue}let id=p.file_stem().and_then(|s|s.to_str()).ok_or_else(||invalid("invalid record filename"))?.to_owned();let record=self.original(&id)?;records.push(Receipt{id,record});}records.sort_by(|a,b|a.id.cmp(&b.id));Ok(records)
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn originals_deduplicate_without_losing_provenance_and_variants_preserve_bytes(){
        let d=tempfile::tempdir().unwrap();let v=Vault::open(d.path().join("vault")).unwrap();let src=d.path().join("master.bin");let converted=d.path().join("sims.bin");fs::write(&src,b"full quality original").unwrap();fs::write(&converted,b"lower target budget").unwrap();
        let a=v.import(&src,"owned original".into(),"owned".into()).unwrap();let b=v.import(&src,"second source".into(),"unknown".into()).unwrap();assert_eq!(a.record.object,b.record.object);assert_ne!(a.id,b.id);assert_eq!(v.list_originals().unwrap().len(),2);
        let x=v.attach_variant(&a.id,&converted,Profile::Sims4,"test-runtime".into(),"test converter 1".into(),"explicit reduction".into()).unwrap();assert_ne!(x.record.object.sha256,a.record.object.sha256);assert_eq!(v.verify_variant(&x.id).unwrap().source_sha256,a.record.object.sha256);
        let dst=d.path().join("restore.bin");v.restore_original(&a.id,&dst).unwrap();assert_eq!(fs::read(&dst).unwrap(),b"full quality original");assert!(v.restore_original(&a.id,&dst).is_err());assert_eq!(fs::read(&src).unwrap(),b"full quality original");
    }
    #[test] fn corrupt_objects_and_bad_ids_fail_closed(){let d=tempfile::tempdir().unwrap();let v=Vault::open(d.path().join("vault")).unwrap();let p=d.path().join("a");fs::write(&p,b"good").unwrap();let a=v.import(&p,"fixture".into(),"owned".into()).unwrap();fs::write(v.object_path(&a.record.object.sha256).unwrap(),b"bad").unwrap();assert!(v.verify_original(&a.id).is_err());assert!(v.original("../escape").is_err());assert!(v.restore_original(&a.id,&d.path().join("out")).is_err());assert!(!d.path().join("out").exists());}
}
