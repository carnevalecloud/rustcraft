use macroquad::prelude::*;
use crate::world::World;

const RADIUS:f32=0.30;
const BODY:f32=1.80;
const EYE:f32=1.62;

pub struct Player { pub feet:Vec3, pub yaw:f32, pub pitch:f32, velocity_y:f32, grounded:bool }
impl Player {
    pub fn new(w:&World)->Self { Self{feet:w.spawn(),yaw:0.0,pitch:-0.12,velocity_y:0.,grounded:false} }
    pub fn eye(&self)->Vec3 { self.feet+Vec3::Y*EYE }
    pub fn direction(&self)->Vec3 {
        vec3(self.yaw.sin()*self.pitch.cos(),self.pitch.sin(),-self.yaw.cos()*self.pitch.cos())
    }
    pub fn look(&mut self,delta:Vec2) {
        self.yaw-=delta.x*2.6;
        self.pitch=(self.pitch+delta.y*2.0).clamp(-1.54,1.54);
    }
    pub fn update(&mut self,w:&World,dt:f32,input:Vec2,jump:bool,sprint:bool,swim_up:bool,swim_down:bool)->f32 {
        let f=vec3(self.yaw.sin(),0.,-self.yaw.cos());
        let r=vec3(self.yaw.cos(),0.,self.yaw.sin());
        let wet=w.submerged(self.feet+Vec3::Y*0.8)||w.submerged(self.feet+Vec3::Y*0.2);
        let speed=if wet {3.0}else if sprint {7.0} else {4.6};
        let movement=(f*input.y+r*input.x).normalize_or_zero()*speed;
        if !wet && jump && self.grounded { self.velocity_y=7.0; self.grounded=false; }
        let mut fall_damage=0.0f32;
        let steps=(dt/0.008).ceil().max(1.) as usize;
        let step=dt/steps as f32;
        for _ in 0..steps {
            if wet {
                let target=if swim_up {3.8}else if swim_down {-2.7}else{-0.35};
                self.velocity_y+=(target-self.velocity_y)*(step*8.).min(1.);
            }else{
                self.velocity_y=(self.velocity_y-21.0*step).max(-30.);
            }
            self.move_axis(w,0,movement.x*step);
            self.move_axis(w,2,movement.z*step);
            let dy=self.velocity_y*step;
            self.grounded=false;
            if !self.move_axis(w,1,dy) {
                if dy<0.&&!wet{fall_damage=fall_damage.max(((-self.velocity_y-11.)*0.65).max(0.));}
                self.grounded=dy<0.;
                self.velocity_y=0.;
            }
        }
        fall_damage
    }
    fn move_axis(&mut self,w:&World,axis:usize,amount:f32)->bool {
        if amount.abs()<1e-8 { return true; }
        let mut p=self.feet; p[axis]+=amount;
        if !collides(w,p) { self.feet=p; return true; }
        // Walk uphill on the continuous field; never step through full walls.
        if w.smooth()&&axis!=1&&self.velocity_y<=0.&&collides(w,self.feet-Vec3::Y*0.07){
            for rise in [0.06,0.12,0.20,0.30]{
                let raised=self.feet+Vec3::Y*rise;
                let mut candidate=raised;candidate[axis]+=amount;
                if !collides(w,raised)&&!collides(w,candidate){self.feet=candidate;return true;}
            }
        }
        // Move to the nearest safe point rather than hovering above surfaces.
        let mut lo=0.; let mut hi=1.;
        for _ in 0..10 {
            let mid=(lo+hi)*0.5;
            let mut candidate=self.feet; candidate[axis]+=amount*mid;
            if collides(w,candidate) { hi=mid; } else { lo=mid; }
        }
        self.feet[axis]+=amount*lo;
        false
    }
    pub fn intersects(&self,p:IVec3)->bool { overlaps(self.feet,p) }
}

fn overlaps(feet:Vec3,p:IVec3)->bool {
    let b=p.as_vec3(); let min=feet-vec3(RADIUS,0.,RADIUS); let max=feet+vec3(RADIUS,BODY,RADIUS);
    min.x<b.x+1. && max.x>b.x && min.y<b.y+1. && max.y>b.y && min.z<b.z+1. && max.z>b.z
}
pub fn collides(w:&World,feet:Vec3)->bool {
    let min=(feet-vec3(RADIUS,0.,RADIUS)).floor().as_ivec3();
    let max=(feet+vec3(RADIUS,BODY,RADIUS)).floor().as_ivec3();
    for z in min.z..=max.z { for y in min.y..=max.y { for x in min.x..=max.x {
        let p=ivec3(x,y,z);
        if w.solid(p)&&overlaps(feet,p)&&(!w.smooth()||!crate::terrain::natural(w.get(p))) { return true; }
    }}}
    if w.smooth(){
        // Sample the same piecewise-linear density used by the visible mesh.
        // A dense body grid prevents the player from entering most sloped walls.
        for x in [-RADIUS,0.,RADIUS]{for z in [-RADIUS,0.,RADIUS]{for i in 0..=7{
            let y=0.002+(BODY-0.004)*i as f32/7.;
            if crate::terrain::sample(w,feet+vec3(x,y,z))>0.002{return true;}
        }}}
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Block;
    #[test] fn water_allows_player_collision_space(){
        let mut w=World::empty();w.blank_chunk((0,0));
        w.set(ivec3(2,1,2),Block::Water);
        assert!(!collides(&w,vec3(2.5,1.,2.5)));
    }
    #[test] fn collision_and_placement() {
        let mut w=World::empty(); w.blank_chunk((0,0)); w.set(ivec3(2,0,2),Block::Stone);
        assert!(!collides(&w,vec3(2.5,1.,2.5)));
        assert!(collides(&w,vec3(2.5,0.9,2.5)));
        assert!(overlaps(vec3(2.5,1.,2.5),ivec3(2,2,2)));
        assert!(!overlaps(vec3(2.5,1.,2.5),ivec3(2,0,2)));
    }
}
