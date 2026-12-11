use macroquad::prelude::*;
use serde::{Serialize,Deserialize};
use crate::{world::{World,HEIGHT,chunk_key,raycast,hash},player::{Player,collides},inventory::{Item,Inventory}};
#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct Vitals{pub health:f32,pub hunger:f32,pub oxygen:f32,#[serde(default)] pub damage_clock:f32}
impl Default for Vitals{fn default()->Self{Self{health:20.,hunger:20.,oxygen:20.,damage_clock:0.}}}
impl Vitals{
    pub fn valid(&self)->bool{[self.health,self.hunger,self.oxygen].iter().all(|v|v.is_finite()&&(0.0..=20.0).contains(v))&&self.damage_clock.is_finite()&&(0.0..=2.0).contains(&self.damage_clock)}
    pub fn dead(&self)->bool{self.health<=0.}
    pub fn hurt(&mut self,n:f32){self.health=(self.health-n.max(0.)).max(0.);}
    pub fn eat(&mut self,item:Item)->bool{
        if self.hunger>=20.{return false;}
        let n=match item{Item::RawMeat=>2.,Item::CookedMeat=>7.,_=>return false};
        self.hunger=(self.hunger+n).min(20.);true
    }
    pub fn update(&mut self,dt:f32,underwater:bool,moving:bool,sprint:bool,fall:f32){
        if self.dead(){return;}
        self.hurt(fall);
        self.hunger=(self.hunger-dt*(0.009+if moving{if sprint{0.045}else{0.014}}else{0.})).max(0.);
        self.oxygen=if underwater{(self.oxygen-dt*1.35).max(0.)}else{(self.oxygen+dt*8.).min(20.)};
        self.damage_clock+=dt;
        if self.damage_clock>=1. {
            self.damage_clock-=1.;
            if self.oxygen<=0.{self.hurt(2.);}
            if self.hunger<=0.{self.hurt(1.);}
            if self.hunger>=18.&&self.health>0.&&self.health<20.{self.health=(self.health+0.5).min(20.);self.hunger=(self.hunger-0.12).max(0.);}
        }
    }
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Kind{Grazer,Stalker}
struct Mob{kind:Kind,pos:Vec3,health:f32,vy:f32,heading:Vec3,turn:f32,attack:f32}
pub struct Mobs{mobs:Vec<Mob>,spawn_clock:f32,serial:u32,cooldown:f32}
impl Mobs{
    pub fn new()->Self{Self{mobs:vec![],spawn_clock:0.,serial:0,cooldown:0.}}
    fn spawn(&mut self,w:&World,p:&Player,night:bool){
        if self.mobs.len()>=18{return;}
        self.serial=self.serial.wrapping_add(1);
        let n=hash(self.serial as i32,p.feet.x as i32,w.seed());
        let angle=n as f32/u32::MAX as f32*std::f32::consts::TAU;
        let r=12.+(n%12) as f32;
        let x=(p.feet.x+r*angle.cos()).floor() as i32;let z=(p.feet.z+r*angle.sin()).floor() as i32;
        if !w.loaded(chunk_key(x,z)){return;}
        let Some(y)=(1..HEIGHT).rev().find(|&y|w.get(ivec3(x,y,z)).is_solid())else{return;};
        let pos=vec3(x as f32+0.5,y as f32+1.01,z as f32+0.5);
        if w.submerged(pos)||collides(w,pos)||w.get(ivec3(x,y,z))==crate::world::Block::Leaves{return;}
        let kind=if night&&n%3!=0{Kind::Stalker}else{Kind::Grazer};
        self.mobs.push(Mob{kind,pos,health:if kind==Kind::Stalker{12.}else{8.},vy:0.,heading:vec3(angle.cos(),0.,angle.sin()),turn:2.,attack:0.});
    }
    pub fn update(&mut self,w:&World,p:&Player,v:&mut Vitals,dt:f32,night:bool){
        self.cooldown=(self.cooldown-dt).max(0.);
        self.spawn_clock+=dt;if self.spawn_clock>=3.{self.spawn_clock=0.;self.spawn(w,p,night);}
        self.mobs.retain(|m|m.health>0.&&(m.pos-p.feet).length_squared()<52.*52.&&(night||m.kind!=Kind::Stalker));
        for m in &mut self.mobs{
            let to=p.feet-m.pos;
            let flat=vec3(to.x,0.,to.z);
            let dist=flat.length();
            m.turn-=dt;m.attack=(m.attack-dt).max(0.);
            let chase=m.kind==Kind::Stalker&&dist<22.;
            if chase{m.heading=flat.normalize_or_zero();}
            else if m.turn<=0.{m.heading=vec3(-m.heading.z,0.,m.heading.x);m.turn=3.+(m.pos.x.abs()%3.);}
            let speed=if chase{if dist<1.1{0.}else{2.1}}else{0.7};
            let delta=m.heading*speed*dt;
            let mut blocked=false;
            for axis in [0,2]{let mut candidate=m.pos;candidate[axis]+=delta[axis];if !collides(w,candidate){m.pos=candidate;}else{blocked=true;}}
            let grounded=collides(w,m.pos-Vec3::Y*0.08);
            if blocked&&grounded{m.vy=6.8;}
            m.vy=(m.vy-21.*dt).max(-24.);
            let target=m.pos+Vec3::Y*m.vy*dt;
            if !collides(w,target){m.pos=target;}else{m.vy=0.;}
            if chase&&to.length()<1.8&&m.attack<=0.{
                let from=m.pos+Vec3::Y*0.9;let diff=p.eye()-from;
                if raycast(w,from,diff,diff.length()).is_none(){v.hurt(2.);m.attack=1.2;}
            }
        }
    }
    pub fn hit(&mut self,w:&World,p:&Player,inv:&mut Inventory,selected:usize)->bool{
        if self.cooldown>0.{return false;}
        let eye=p.eye();let dir=p.direction();
        let reach=raycast(w,eye,dir,3.2).map(|h| (h.block.as_vec3()+Vec3::splat(0.5)-eye).dot(dir)-0.6).unwrap_or(3.2).max(0.);
        let mut target=None;let mut best=reach;
        for (i,m) in self.mobs.iter().enumerate(){
            let d=m.pos+Vec3::Y*0.75-eye;let t=d.dot(dir);
            if t>0.&&t<best&&(d-dir*t).length_squared()<0.55*0.55{best=t;target=Some(i);}
        }
        let Some(i)=target else{return false;};
        let item=inv.item(selected);
        let damage=match item{Some(Item::WoodSword)=>4.,Some(Item::StoneSword)=>5.,Some(Item::IronSword)=>7.,Some(Item::DiamondSword)=>9.,_=>2.};
        self.cooldown=0.45;
        self.mobs[i].health-=damage;
        if self.mobs[i].health<=0.{
            if self.mobs[i].kind==Kind::Grazer{let _=inv.insert(Item::RawMeat,2);}
            self.mobs.swap_remove(i);
        }
        inv.wear(selected);true
    }
    pub fn draw(&self){
        for m in &self.mobs{
            let c=if m.kind==Kind::Stalker{Color::from_rgba(61,100,80,255)}else{Color::from_rgba(151,106,74,255)};
            if m.kind==Kind::Grazer{
                draw_cube(m.pos+Vec3::Y*0.62,vec3(0.78,0.68,1.0),None,c);
                draw_cube(m.pos+Vec3::Y*0.85+m.heading*0.48,Vec3::splat(0.45),None,c);
                for x in [-0.25,0.25]{for z in [-0.33,0.33]{draw_cube(m.pos+vec3(x,0.23,z),vec3(0.17,0.46,0.17),None,BROWN);}}
            }else{
                draw_cube(m.pos+Vec3::Y*1.04,vec3(0.55,0.72,0.32),None,c);
                draw_cube(m.pos+Vec3::Y*1.56,Vec3::splat(0.48),None,c);
                for x in [-0.17,0.17]{draw_cube(m.pos+vec3(x,0.35,0.),vec3(0.23,0.70,0.26),None,DARKGRAY);}
            }
        }
    }
}
pub fn hud(v:&Vitals,x:f32,y:f32,underwater:bool){
    for (i,(label,value,color)) in [("HP",v.health,RED),("FOOD",v.hunger,GOLD),("AIR",v.oxygen,SKYBLUE)].into_iter().enumerate(){
        if i==2&&!underwater&&value>=20.{continue;}
        let yy=y+i as f32*19.;
        draw_text(label,x,yy+13.,16.,WHITE);draw_rectangle(x+47.,yy,118.,13.,Color::new(0.,0.,0.,0.7));
        draw_rectangle(x+49.,yy+2.,114.*(value/20.).clamp(0.,1.),9.,color);
    }
}
#[cfg(test)]
mod tests{use super::*;#[test]fn drowning_and_food(){let mut v=Vitals::default();for _ in 0..20{v.update(1.,true,false,false,0.);}assert!(v.health<20.);v.hunger=10.;assert!(v.eat(Item::CookedMeat));assert_eq!(v.hunger,17.);v.hurt(100.);assert!(v.dead());}}
