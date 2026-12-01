//! Shared TestGrid v1 intake and finite process proof. Not the full legacy live runtime adapter.
//! Explicit approval is mandatory. Commands are never constructed from shell strings.
use crate::artifact::fingerprint_file;
use regex::Regex;
use serde_json::{Value,json};
use std::{fs::{self, File}, io, path::{Path,PathBuf}, process::{Command,Stdio}, thread, time::{Duration,Instant}};

fn invalid(s: impl Into<String>) -> io::Error { io::Error::new(io::ErrorKind::InvalidInput,s.into()) }
fn required<'a>(v:&'a Value,key:&str)->io::Result<&'a str>{v[key].as_str().filter(|s| !s.trim().is_empty()).ok_or_else(||invalid(format!("missing {key}")))}
fn optional_array<'a>(v:&'a Value,key:&str)->io::Result<&'a [Value]>{if v.get(key).is_none()||v[key].is_null(){return Ok(&[])}v[key].as_array().map(Vec::as_slice).ok_or_else(||invalid(format!("{key} must be an array")))}
fn string_array(v:&Value,key:&str)->io::Result<Vec<String>>{optional_array(v,key)?.iter().map(|x|x.as_str().map(str::to_owned).ok_or_else(||invalid(format!("{key} must contain strings")))).collect()}
fn digest(v:&Value)->bool{v.as_str().is_some_and(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit()))}
fn safe_relative(p:&Path)->bool{!p.as_os_str().is_empty()&&p.components().all(|c|matches!(c,std::path::Component::Normal(_)))}
fn existing_inside(root:&Path,p:&Path)->io::Result<PathBuf>{let path=if p.is_absolute(){p.to_path_buf()}else{root.join(p)}.canonicalize()?;if !path.starts_with(root){return Err(invalid("path escapes approved workspace"))}Ok(path)}

/// Validate the legacy schema and identify unsupported execution behavior before any process starts.
pub fn validate(v:&Value)->io::Result<Value>{
    if v["schemaVersion"]!=1{return Err(invalid("unsupported TestGrid schema version"))}
    required(v,"name")?;
    let edition=required(v,"edition")?;
    if !matches!(edition,"java"|"bedrock"|"cross-edition"|"generic"){return Err(invalid("unsupported edition"))}
    let timeout=v["timeoutSeconds"].as_u64().filter(|&x|(1..=86400).contains(&x)).ok_or_else(||invalid("timeoutSeconds must be 1..86400"))?;
    let runtime=&v["runtime"];
    if !runtime.is_object(){return Err(invalid("runtime must be an object"))}
    if required(runtime,"executable").is_err()&&required(runtime,"jar").is_err(){return Err(invalid("runtime executable or jar required"))}
    string_array(runtime,"arguments")?;string_array(runtime,"jvmArguments")?;
    let mut blockers=Vec::new();
    if edition!="generic"||runtime["kind"]!="build-or-tool"{blockers.push("native finite runner only supports generic build-or-tool; use live adapters for game runtimes".to_owned());}
    for key in ["jar","javaPath","jvmArguments","environment","stop"]{if runtime.get(key).is_some_and(|v|!v.is_null()){blockers.push(format!("runtime {key} not supported by finite runner"));}}
    for key in runtime.as_object().unwrap().keys(){if !matches!(key.as_str(),"kind"|"executable"|"arguments"|"workingDirectory"|"jar"|"javaPath"|"jvmArguments"|"environment"|"stop"){blockers.push(format!("unknown runtime field {key}"));}}
    let exit_codes=optional_array(v,"expectedExitCodes")?;
    if exit_codes.iter().any(|x|x.as_i64().is_none_or(|n|i32::try_from(n).is_err())){return Err(invalid("invalid expected exit code"))}
    for key in v.as_object().ok_or_else(||invalid("manifest must be object"))?.keys(){if !matches!(key.as_str(),"schemaVersion"|"name"|"description"|"edition"|"gameVersion"|"loader"|"timeoutSeconds"|"expectedExitCodes"|"runtime"|"steps"|"artifacts"){blockers.push(format!("unknown manifest field {key}"));}}
    let steps=optional_array(v,"steps")?;
    for (i,step) in steps.iter().enumerate(){
        let t=required(step,"type")?;
        if !matches!(t,"wait-log"|"assert-log"|"deny-log"|"tcp"|"java-ping"|"bedrock-ping"|"rcon"|"file-exists"|"sha256"|"command"|"sleep"){return Err(invalid(format!("unknown step type {t}")))}
        if !step["timeoutSeconds"].as_u64().is_some_and(|n|n>=1&&n<=timeout){return Err(invalid(format!("step {} invalid timeout",i+1)))}
        if matches!(t,"wait-log"|"assert-log"|"deny-log"){Regex::new(required(step,"pattern")?).map_err(|e|invalid(e.to_string()))?;}
        if matches!(t,"file-exists"|"sha256"){required(step,"path")?;}
        if t=="sha256"&&!digest(&step["sha256"]){return Err(invalid("invalid sha256 assertion"))}
        if matches!(t,"tcp"|"java-ping"|"bedrock-ping"|"rcon"){required(step,"address")?;}
        if t=="rcon"{required(step,"command")?;required(step,"passwordEnv")?;}
        if t=="command"{required(step,"executable")?;string_array(step,"arguments")?;}
        if !matches!(t,"assert-log"|"deny-log"|"file-exists"|"sha256"){blockers.push(format!("step {} requires live/auxiliary adapter: {t}",i+1));}
        // Never silently ignore an execution-affecting field in a supposedly supported run.
        for key in step.as_object().unwrap().keys(){if !matches!(key.as_str(),"name"|"type"|"timeoutSeconds"|"pattern"|"path"|"sha256"|"optional"){blockers.push(format!("step {} requires field {key}",i+1));}}
        if step.get("optional").is_some_and(|x|!x.is_boolean()){return Err(invalid("optional must be boolean"))}
    }
    let artifacts=optional_array(v,"artifacts")?;
    for a in artifacts{required(a,"path")?;if a.get("optional").is_some_and(|x|!x.is_boolean()){return Err(invalid("artifact optional must be boolean"))}for key in a.as_object().unwrap().keys(){if !matches!(key.as_str(),"name"|"path"|"optional"){blockers.push(format!("unsupported artifact field {key}"));}}}
    Ok(json!({"schema_version":1,"valid":true,"finite_runner_supported":blockers.is_empty(),"execution_blockers":blockers,"steps":steps.len(),"artifacts":artifacts.len(),"runtime_verified":false}))
}
pub fn read_manifest(path:&Path)->io::Result<Value>{serde_json::from_reader(File::open(path)?).map_err(|e|invalid(e.to_string()))}

/// Only finite generic commands and post-exit assertions are currently qualified here.
/// Live wait-log, game lifecycle, RCON, process trees and services remain explicit adapters.
pub fn run_finite(v:&Value, workspace:&Path, approved:bool)->io::Result<Value>{
    if !approved{return Err(invalid("explicit --approve required; review executable and arguments first"))}
    let assessment=validate(v)?;
    if assessment["finite_runner_supported"]!=true{return Err(invalid(format!("unsupported finite execution: {}",assessment["execution_blockers"])))}
    let root=workspace.canonicalize()?;
    if !root.is_dir(){return Err(invalid("workspace must be a directory"))}
    let runtime=&v["runtime"];
    let wd=runtime["workingDirectory"].as_str().filter(|s|!s.is_empty()).unwrap_or(".");
    let cwd=existing_inside(&root,Path::new(wd))?;
    if !cwd.is_dir(){return Err(invalid("working directory must be a directory"))}
    let executable=required(runtime,"executable")?;
    // Reject ambiguous relative path resolution. Bare PATH programs are not automatically trusted.
    let exe=Path::new(executable);
    if !exe.is_absolute()||!exe.is_file(){return Err(invalid("finite runner requires an explicit existing absolute executable path"))}
    let exe=exe.canonicalize()?;
    let args=string_array(runtime,"arguments")?;
    let steps=optional_array(v,"steps")?;let artifacts=optional_array(v,"artifacts")?;
    for item in steps.iter().filter(|s|matches!(s["type"].as_str(),Some("file-exists"|"sha256"))).chain(artifacts.iter()){
        if !safe_relative(Path::new(required(item,"path")?)){return Err(invalid("evidence paths must be workspace-relative without traversal"))}
    }
    // New unique output dir; private by default, no existing artifact overwritten.
    let run=tempfile::Builder::new().prefix("mw-testgrid-").tempdir_in(&root)?.keep();
    let logfile=run.join("combined.log");let log=File::create(&logfile)?;
    let started=Instant::now();let timeout=Duration::from_secs(v["timeoutSeconds"].as_u64().unwrap());
    let mut child=Command::new(&exe).args(&args).current_dir(&cwd).stdin(Stdio::null()).stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log)).spawn()?;
    let pid=child.id();
    let (status,timed_out)=loop{match child.try_wait(){Ok(Some(s))=>break (s,false),Ok(None)=>{},Err(e)=>{let _=child.kill();let _=child.wait();return Err(e)}}if started.elapsed()>=timeout{let _=child.kill();break (child.wait()?,true)}thread::sleep(Duration::from_millis(15));};
    let expected=optional_array(v,"expectedExitCodes")?;let exit_ok=status.code().is_some_and(|c|if expected.is_empty(){c==0}else{expected.iter().any(|x|x.as_i64()==Some(i64::from(c)))});
    let mut passed=exit_ok&&!timed_out;
    let mut results=Vec::new();let mut captures=Vec::new();
    let log_bytes=fs::read(&logfile)?;let text=String::from_utf8_lossy(&log_bytes);
    for step in steps{
        let t=required(step,"type")?;
        let (ok,evidence)=match t{
            "assert-log"|"deny-log"=>{let matched=Regex::new(required(step,"pattern")?).map_err(|e|invalid(e.to_string()))?.is_match(&text);(if t=="assert-log"{matched}else{!matched},json!({"matched":matched,"phase":"post-exit"}))},
            "file-exists"|"sha256"=>{match existing_inside(&cwd,Path::new(required(step,"path")?)){
                Ok(p) if p.starts_with(&root)&&p.is_file()=>{if t=="file-exists"{(true,json!({"exists":true}))}else{match fingerprint_file(&p){Ok(fp)=>(fp.sha256.eq_ignore_ascii_case(required(step,"sha256")?),json!({"sha256":fp.sha256,"bytes":fp.bytes})),Err(e)=>(false,json!({"error":e.to_string()}))}}},_ => (false,json!({"error":"missing or outside workspace"}))}},
            _=>unreachable!("preflight blocks unsupported steps")
        };
        let optional=step["optional"]==true;if !ok&&!optional{passed=false}results.push(json!({"name":step["name"],"type":t,"passed":ok,"optional":optional,"evidence":evidence}));
    }
    let capture_dir=run.join("artifacts");fs::create_dir(&capture_dir)?;
    for (i,a) in artifacts.iter().enumerate(){
        let optional=a["optional"]==true;let result=(||->io::Result<Value>{let src=existing_inside(&cwd,Path::new(required(a,"path")?))?;if !src.starts_with(&root)||!src.is_file(){return Err(invalid("artifact outside workspace or not a file"))}let fp=fingerprint_file(&src)?;let dst=capture_dir.join(format!("{:04}-artifact",i+1));fs::copy(&src,&dst)?;let copied=fingerprint_file(&dst)?;if fp!=copied||fingerprint_file(&src)?!=fp{fs::remove_file(&dst)?;return Err(invalid("artifact changed during capture"))}Ok(json!({"name":a["name"],"source_path":a["path"],"capture":dst,"sha256":fp.sha256,"bytes":fp.bytes,"passed":true}))})();
        match result{Ok(r)=>captures.push(r),Err(e)=>{if !optional{passed=false}captures.push(json!({"name":a["name"],"source_path":a["path"],"passed":false,"optional":optional,"error":e.to_string()}))}}
    }
    let report_path=run.join("report.json");let report=json!({"name":v["name"],"mode":"finite-local-post-exit","status":if passed{"passed"}else{"failed"},"pid":pid,"exit_code":status.code(),"timed_out":timed_out,"duration_ms":started.elapsed().as_millis(),"run_directory":run,"log_path":logfile,"log_sha256":fingerprint_file(&logfile)?.sha256,"report_path":report_path,"steps":results,"artifacts":captures,"game_runtime_verified":false,"process_tree_containment_verified":false});
    fs::write(&report_path,serde_json::to_vec_pretty(&report).map_err(|e|invalid(e.to_string()))?)?;
    Ok(report)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn unsupported_live_execution_never_launches(){let v=json!({"schemaVersion":1,"name":"live","edition":"java","timeoutSeconds":5,"runtime":{"kind":"java-server","executable":"java"},"steps":[{"type":"wait-log","timeoutSeconds":4,"pattern":"ready"}]});assert_eq!(validate(&v).unwrap()["finite_runner_supported"],false);assert!(run_finite(&v,Path::new("."),true).is_err());}
    #[cfg(unix)]
    #[test]fn executes_real_finite_process_and_captures_exact_bytes(){let temp=tempfile::tempdir().unwrap();let v=json!({"schemaVersion":1,"name":"finite fixture","edition":"generic","timeoutSeconds":5,"runtime":{"kind":"build-or-tool","executable":"/bin/sh","arguments":["-c","printf 'WORKSHOP_READY\\n'; printf 'evidence' > fixture.txt"]},"steps":[{"type":"assert-log","timeoutSeconds":2,"pattern":"WORKSHOP_READY"},{"type":"deny-log","timeoutSeconds":2,"pattern":"NOT_EXPECTED"},{"type":"file-exists","timeoutSeconds":2,"path":"fixture.txt"}],"artifacts":[{"name":"fixture","path":"fixture.txt"}]});assert!(run_finite(&v,temp.path(),false).is_err());let r=run_finite(&v,temp.path(),true).unwrap();assert_eq!(r["status"],"passed");assert_eq!(r["artifacts"][0]["bytes"],8);assert_eq!(r["artifacts"][0]["sha256"],fingerprint_file(&temp.path().join("fixture.txt")).unwrap().sha256);assert!(Path::new(r["report_path"].as_str().unwrap()).is_file());}
    #[cfg(windows)]
    #[test]fn windows_finite_process_and_evidence(){let temp=tempfile::tempdir().unwrap();let exe=std::env::var("ComSpec").or_else(|_|std::env::var("COMSPEC")).unwrap();let v=json!({"schemaVersion":1,"name":"windows finite fixture","edition":"generic","timeoutSeconds":15,"runtime":{"kind":"build-or-tool","executable":exe,"arguments":["/D","/C","echo WORKSHOP_READY & echo evidence>fixture.txt"]},"steps":[{"type":"assert-log","timeoutSeconds":5,"pattern":"WORKSHOP_READY"},{"type":"file-exists","timeoutSeconds":5,"path":"fixture.txt"}],"artifacts":[{"name":"fixture","path":"fixture.txt"}]});let r=run_finite(&v,temp.path(),true).unwrap();assert_eq!(r["status"],"passed");assert_eq!(r["artifacts"][0]["sha256"],fingerprint_file(&temp.path().join("fixture.txt")).unwrap().sha256);}
    #[cfg(unix)]
    #[test]fn failed_assertion_and_timeout_are_not_passes(){let temp=tempfile::tempdir().unwrap();let mut v=json!({"schemaVersion":1,"name":"failure fixture","edition":"generic","timeoutSeconds":1,"runtime":{"kind":"build-or-tool","executable":"/bin/sh","arguments":["-c","printf done"]},"steps":[{"type":"assert-log","timeoutSeconds":1,"pattern":"absent"}]});let r=run_finite(&v,temp.path(),true).unwrap();assert_eq!(r["status"],"failed");v["runtime"]["arguments"]=json!(["-c","while :; do :; done"]);let r=run_finite(&v,temp.path(),true).unwrap();assert_eq!(r["status"],"failed");assert_eq!(r["timed_out"],true);}
    #[test]fn rejects_invalid_hash_and_unknown_step(){let mut v=json!({"schemaVersion":1,"name":"test","edition":"generic","timeoutSeconds":5,"runtime":{"kind":"build-or-tool","executable":"test"},"steps":[{"type":"sha256","timeoutSeconds":1,"path":"a","sha256":"bad"}]});assert!(validate(&v).is_err());v["steps"][0]["type"]=json!("unexpected");assert!(validate(&v).is_err());}
}
