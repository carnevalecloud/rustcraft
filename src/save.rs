use std::{fs,io::{self,Write},path::{Path,PathBuf},time::{SystemTime,UNIX_EPOCH}};
use serde::{Serialize,Deserialize};
use macroquad::prelude::*;
use crate::{world::{World,Block,HEIGHT,HOTBAR,chunk_key},player::{Player,collides}};

const FORMAT:u32=2;
use crate::inventory::Session;
const MAX_BYTES:u64=64*1024*1024;
pub const ROOT:&str="worlds";

#[derive(Debug,Serialize,Deserialize)]
pub struct Edit { pub x:i32,pub y:i32,pub z:i32,pub block:Block }
#[derive(Debug,Serialize,Deserialize)]
pub struct Save {
    format:u32,generator:u32,
    pub name:String,pub seed:u32,
    pub position:[f32;3],pub yaw:f32,pub pitch:f32,pub time:f32,pub selected:usize,
    pub edits:Vec<Edit>,
    #[serde(default)] pub session:Session,
}
fn invalid(msg:&str)->io::Error{io::Error::new(io::ErrorKind::InvalidData,msg)}
fn bounded(v:i32)->bool{(-10_000_000..=10_000_000).contains(&v)}
impl Save {
    pub fn capture(name:&str,w:&World,p:&Player,time:f32,selected:usize,session:&Session)->Self{
        let mut edits:Vec<_>=w.edits().map(|(p,block)|Edit{x:p.x,y:p.y,z:p.z,block}).collect();
        edits.sort_unstable_by_key(|e|(e.x,e.z,e.y));
        Self{format:FORMAT,generator:w.generator(),name:name.into(),seed:w.seed(),
            position:[p.feet.x,p.feet.y,p.feet.z],yaw:p.yaw,pitch:p.pitch,time,selected,edits,session:session.clone()}
    }
    fn validate(&self)->io::Result<()> {
        if !(self.format==1||self.format==FORMAT)||!matches!(self.generator,4|6|8|9){return Err(invalid("Unsupported save or terrain generator version"));}
        if self.name.trim().is_empty()||self.name.chars().count()>48||self.name.chars().any(char::is_control){return Err(invalid("Invalid world name"));}
        if !self.position.iter().all(|v|v.is_finite())||self.position[0].abs()>10_000_000.||self.position[2].abs()>10_000_000.||self.position[1]<0.||self.position[1]>(HEIGHT+16) as f32{return Err(invalid("Invalid player position"));}
        if !self.yaw.is_finite()||!self.pitch.is_finite()||!self.time.is_finite()||self.selected>=HOTBAR.len(){return Err(invalid("Invalid player state"));}
        if self.edits.iter().any(|e|!bounded(e.x)||!bounded(e.z)||e.y<0||e.y>=HEIGHT){return Err(invalid("Invalid block edit"));}
        if !self.session.vitals.valid()||!self.session.inventory.valid(){return Err(invalid("Invalid inventory"));}
        Ok(())
    }
    pub fn restore(&self)->(World,Player) {
        let pos=vec3(self.position[0],self.position[1],self.position[2]);
        let mut w=World::restore(self.seed,self.generator,self.edits.iter().map(|e|(ivec3(e.x,e.y,e.z),e.block)),chunk_key(pos.x.floor() as i32,pos.z.floor() as i32));
        let mut p=Player::new(&w);
        if !collides(&w,pos){p.feet=pos;}else{w.ensure_near((0,0));p=Player::new(&w);}
        p.yaw=self.yaw.rem_euclid(std::f32::consts::TAU);p.pitch=self.pitch.clamp(-1.54,1.54);
        (w,p)
    }
}
pub fn read(path:&Path)->io::Result<Save>{
    if fs::metadata(path)?.len()>MAX_BYTES{return Err(invalid("Save exceeds 64 MiB"));}
    let bytes=fs::read(path)?;
    let save:Save=serde_json::from_slice(&bytes).map_err(|e|invalid(&e.to_string()))?;
    save.validate()?;Ok(save)
}
// Write to a sibling temp file, sync it, then replace the previous save in one rename.
// A failed write never truncates the previous world file.
pub fn write(path:&Path,save:&Save)->io::Result<()>{
    save.validate()?;
    let bytes=serde_json::to_vec(save).map_err(|e|invalid(&e.to_string()))?;
    if bytes.len() as u64>MAX_BYTES{return Err(invalid("Save exceeds 64 MiB"));}
    let tmp=path.with_extension("tmp");
    let result=(||{
        let mut file=fs::File::create(&tmp)?;
        file.write_all(&bytes)?;file.sync_all()?;drop(file);
        fs::rename(&tmp,path)?;
        Ok(())
    })();
    if result.is_err(){let _=fs::remove_file(&tmp);}
    result
}
pub fn new_path()->io::Result<PathBuf>{
    fs::create_dir_all(ROOT)?;
    let t=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    for i in 0..1000 {
        let p=Path::new(ROOT).join(format!("{:032x}-{:03}.json",t,i));
        if !p.exists(){return Ok(p);}
    }
    Err(invalid("Could not allocate world ID"))
}
pub fn parse_seed(s:&str)->u32{
    let s=s.trim();
    if s.is_empty(){return SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u32;}
    if let Ok(n)=s.parse::<u32>(){return n;}
    s.bytes().fold(2166136261u32,|h,b|(h^b as u32).wrapping_mul(16777619))
}
pub struct Entry {pub path:PathBuf,pub name:String,pub seed:Option<u32>,pub mode:crate::inventory::Mode}
pub fn list()->io::Result<Vec<Entry>>{
    fs::create_dir_all(ROOT)?;
    let mut files=Vec::new();
    for e in fs::read_dir(ROOT)?{
        let e=e?;
        if !e.file_type()?.is_file()||e.path().extension().and_then(|s|s.to_str())!=Some("json"){continue;}
        let name=e.file_name();let name=name.to_string_lossy();
        let Some((a,b))=name.trim_end_matches(".json").split_once('-') else{continue;};
        if a.len()!=32||b.len()!=3||!a.bytes().all(|c|c.is_ascii_hexdigit())||!b.bytes().all(|c|c.is_ascii_digit()){continue;}
        let modified=e.metadata()?.modified().unwrap_or(UNIX_EPOCH);
        let entry=match read(&e.path()){
            Ok(s)=>Entry{path:e.path(),name:s.name,seed:Some(s.seed),mode:s.session.mode},
            Err(_)=>Entry{path:e.path(),name:format!("Unreadable world {}",&a[a.len()-6..]),seed:None,mode:crate::inventory::Mode::Creative},
        };
        files.push((modified,entry));
    }
    files.sort_by(|a,b|b.0.cmp(&a.0).then_with(||a.1.path.cmp(&b.1.path)));
    Ok(files.into_iter().map(|(_,e)|e).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn seed_text_is_stable(){assert_eq!(parse_seed("42"),42);assert_eq!(parse_seed("forest"),parse_seed("forest"));assert_ne!(parse_seed("forest"),parse_seed("ocean"));}
    #[test] fn save_roundtrip(){
        let mut w=World::generate(123);let p=Player::new(&w);
        let edit=ivec3(-1,1,0);assert!(w.set(edit,Block::Planks));
        let save=Save::capture("Test",&w,&p,0.5,3,&Session::default());
        let path=std::env::temp_dir().join(format!("rustcraft-test-{}-{}.json",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        write(&path,&save).unwrap();let got=read(&path).unwrap();let (restored,player)=got.restore();
        assert_eq!(restored.seed(),123);assert_eq!(restored.get(edit),Block::Planks);
        assert_eq!(player.feet,p.feet);assert_eq!(got.selected,3);
        let mut broken=got;broken.generator=999;
        assert!(write(&path,&broken).is_err());assert!(read(&path).is_ok());
        fs::remove_file(path).unwrap();
    }
}
