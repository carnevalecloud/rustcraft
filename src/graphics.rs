use serde::{Serialize,Deserialize};
use std::{fs,io,path::Path};
use crate::world::{MIN_VIEW,MAX_VIEW};
const FILE:&str="rustcraft-graphics.json";
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub enum Shading{Basic,Enhanced}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub enum Clouds{Off,Fast,Full}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub enum Preset{Low,Medium,High,Ultra}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub struct Graphics{
    pub msaa:i32,pub view:i32,pub shading:Shading,pub ambient_occlusion:bool,
    pub clouds:Clouds,pub water_effects:bool,pub atmospheric_sky:bool,pub extended_fog:bool,
}
impl Default for Graphics{fn default()->Self{Self::preset(Preset::High)}}
impl Graphics{
    pub fn preset(p:Preset)->Self{
        match p{
            Preset::Low=>Self{msaa:1,view:16,shading:Shading::Basic,ambient_occlusion:false,clouds:Clouds::Off,water_effects:false,atmospheric_sky:false,extended_fog:false},
            Preset::Medium=>Self{msaa:2,view:40,shading:Shading::Enhanced,ambient_occlusion:true,clouds:Clouds::Fast,water_effects:false,atmospheric_sky:true,extended_fog:false},
            Preset::High=>Self{msaa:4,view:80,shading:Shading::Enhanced,ambient_occlusion:true,clouds:Clouds::Full,water_effects:true,atmospheric_sky:true,extended_fog:true},
            Preset::Ultra=>Self{msaa:8,view:128,shading:Shading::Enhanced,ambient_occlusion:true,clouds:Clouds::Full,water_effects:true,atmospheric_sky:true,extended_fog:true},
        }
    }
    pub fn label(&self)->&'static str{
        for (p,label) in [(Preset::Low,"Low"),(Preset::Medium,"Medium"),(Preset::High,"High"),(Preset::Ultra,"Ultra")]{
            if *self==Self::preset(p){return label;}
        }
        "Custom"
    }
    pub fn sanitize(&mut self){
        self.view=self.view.clamp(MIN_VIEW,MAX_VIEW);
        if !matches!(self.msaa,1|2|4|8){self.msaa=4;}
    }
    pub fn load()->Self{
        let mut g=fs::read(FILE).ok().and_then(|b|serde_json::from_slice::<Self>(&b).ok()).unwrap_or_default();
        g.sanitize();g
    }
    pub fn save(&self)->io::Result<()>{
        let p=Path::new(FILE);let tmp=p.with_extension("json.tmp");
        let bytes=serde_json::to_vec_pretty(self).map_err(|e|io::Error::new(io::ErrorKind::InvalidData,e))?;
        use std::io::Write;
        let mut file=fs::File::create(&tmp)?;file.write_all(&bytes)?;file.sync_all()?;drop(file);
        fs::rename(&tmp,p)
    }
    pub fn startup_msaa(&self)->i32{
        std::env::var("RUSTCRAFT_MSAA").ok().and_then(|v|v.parse::<i32>().ok())
            .filter(|n|matches!(*n,1|2|4|8)).unwrap_or(self.msaa)
    }
}
impl Clouds{pub fn label(self)->&'static str{match self{Self::Off=>"Off",Self::Fast=>"Fast",Self::Full=>"Full"}}
    pub fn next(self)->Self{match self{Self::Off=>Self::Fast,Self::Fast=>Self::Full,Self::Full=>Self::Off}}
    pub fn level(self)->f32{match self{Self::Off=>0.,Self::Fast=>1.,Self::Full=>2.}}}
impl Shading{pub fn label(self)->&'static str{match self{Self::Basic=>"Basic",Self::Enhanced=>"Enhanced"}}
    pub fn next(self)->Self{match self{Self::Basic=>Self::Enhanced,Self::Enhanced=>Self::Basic}}}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn defaults_and_presets(){assert_eq!(Graphics::default().view,80);assert_eq!(Graphics::preset(Preset::Ultra).view,128);assert_eq!(Graphics::preset(Preset::Low).label(),"Low");}
    #[test]fn settings_roundtrip(){let mut g=Graphics::default();g.view=56;assert_eq!(g.label(),"Custom");let b=serde_json::to_vec(&g).unwrap();assert_eq!(serde_json::from_slice::<Graphics>(&b).unwrap(),g);}
    #[test]fn clamps_invalid_values(){let mut g=Graphics::default();g.view=999;g.msaa=7;g.sanitize();assert_eq!(g.view,MAX_VIEW);assert_eq!(g.msaa,4);}
}
