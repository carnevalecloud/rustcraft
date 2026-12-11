use macroquad::prelude::*;

pub const SIZE: i32 = 96;
pub const HEIGHT: i32 = 48;
pub const CHUNK: i32 = 16;
pub const CHUNKS: i32 = SIZE / CHUNK;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Block { Air, Grass, Dirt, Stone, Log, Leaves, Planks }

pub const HOTBAR: [Block; 6] = [Block::Grass, Block::Dirt, Block::Stone, Block::Log, Block::Leaves, Block::Planks];

impl Block {
    pub fn name(self) -> &'static str {
        match self {
            Self::Air => "Air", Self::Grass => "Grass", Self::Dirt => "Dirt",
            Self::Stone => "Stone", Self::Log => "Log", Self::Leaves => "Leaves", Self::Planks => "Planks",
        }
    }
    pub fn color(self, face: usize) -> Color {
        let (r,g,b) = match self {
            Self::Air => (0,0,0),
            Self::Grass if face == 2 => (91,158,61),
            Self::Grass => (117,91,55),
            Self::Dirt => (125,87,56),
            Self::Stone => (123,132,136),
            Self::Log if face == 2 || face == 3 => (175,137,86),
            Self::Log => (103,72,43),
            Self::Leaves => (52,117,48),
            Self::Planks => (190,149,95),
        };
        Color::from_rgba(r,g,b,255)
    }
}

#[derive(Clone)]
pub struct World { blocks: Vec<Block> }

pub fn hash(x: i32, z: i32, seed: u32) -> u32 {
    let mut n = (x as u32).wrapping_mul(0x9e3779b9) ^ (z as u32).wrapping_mul(0x85ebca6b) ^ seed;
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^ (n >> 16)
}

fn noise(x: f32, z: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iz = z.floor() as i32;
    let u = x - ix as f32;
    let v = z - iz as f32;
    let u = u * u * (3.0 - 2.0*u);
    let v = v * v * (3.0 - 2.0*v);
    let h = |a,b| hash(a,b,seed) as f32 / u32::MAX as f32;
    let a = h(ix,iz)*(1.0-u) + h(ix+1,iz)*u;
    let b = h(ix,iz+1)*(1.0-u) + h(ix+1,iz+1)*u;
    a*(1.0-v)+b*v
}

pub fn terrain_height(x: i32, z: i32, seed: u32) -> i32 {
    (8.0 + 15.0*noise(x as f32/25.0,z as f32/25.0,seed)
        + 5.0*noise(x as f32/9.0,z as f32/9.0,seed.wrapping_add(1))
        + 2.0*noise(x as f32/3.0,z as f32/3.0,seed.wrapping_add(2))) as i32
}

impl World {
    pub fn empty() -> Self { Self { blocks: vec![Block::Air; (SIZE*SIZE*HEIGHT) as usize] } }
    pub fn generate(seed: u32) -> Self {
        let mut w = Self::empty();
        for z in 0..SIZE { for x in 0..SIZE {
            let h = terrain_height(x,z,seed);
            for y in 0..=h {
                w.set(ivec3(x,y,z), if y==h { Block::Grass } else if y>=h-3 { Block::Dirt } else { Block::Stone });
            }
        }}
        for z in (3..SIZE-3).step_by(5) { for x in (3..SIZE-3).step_by(5) {
            let n = hash(x,z,seed.wrapping_add(30));
            if n%4 != 0 || ((x-SIZE/2).abs()<7 && (z-SIZE/2).abs()<7) { continue; }
            let x = x + ((n>>8)%3) as i32 - 1;
            let z = z + ((n>>12)%3) as i32 - 1;
            let y = terrain_height(x,z,seed);
            let top = y + 4 + ((n>>16)%2) as i32;
            for dy in -2i32..=1 { for dz in -2i32..=2 { for dx in -2i32..=2 {
                let p = ivec3(x+dx,top+dy,z+dz);
                let radius = if dy == 1 { 1 } else { 2 };
                if dx.abs()<=radius && dz.abs()<=radius && dx.abs()+dz.abs()<=radius+1 && w.get(p)==Block::Air {
                    w.set(p,Block::Leaves);
                }
            }}}
            for yy in y+1..=top { w.set(ivec3(x,yy,z),Block::Log); }
        }}
        w
    }
    fn index(p: IVec3) -> Option<usize> {
        if p.x<0 || p.z<0 || p.y<0 || p.x>=SIZE || p.z>=SIZE || p.y>=HEIGHT { None }
        else { Some((p.x + SIZE*(p.z + SIZE*p.y)) as usize) }
    }
    pub fn inside(p: IVec3) -> bool { Self::index(p).is_some() }
    pub fn get(&self,p: IVec3) -> Block { Self::index(p).map(|i|self.blocks[i]).unwrap_or(Block::Air) }
    pub fn set(&mut self,p: IVec3,b: Block) -> bool {
        if let Some(i)=Self::index(p) {
            if self.blocks[i]==b { return false; }
            self.blocks[i]=b; true
        } else { false }
    }
    pub fn solid(&self,p: IVec3) -> bool {
        p.y<0 || p.x<0 || p.x>=SIZE || p.z<0 || p.z>=SIZE || self.get(p)!=Block::Air
    }
    pub fn spawn(&self) -> Vec3 {
        let x=SIZE/2; let z=SIZE/2;
        let y=(0..HEIGHT).rev().find(|&y|self.get(ivec3(x,y,z))!=Block::Air).unwrap_or(0);
        vec3(x as f32+0.5,y as f32+1.01,z as f32+0.5)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hit { pub block: IVec3, pub normal: IVec3 }

pub fn raycast(w: &World, origin: Vec3, direction: Vec3, reach: f32) -> Option<Hit> {
    if direction.length_squared()<1e-10 { return None; }
    let d=direction.normalize();
    let mut p=origin.floor().as_ivec3();
    let step=ivec3(d.x.signum() as i32,d.y.signum() as i32,d.z.signum() as i32);
    let axis = |o:f32,v:f32,c:i32| {
        if v.abs()<1e-8 { (f32::INFINITY,f32::INFINITY) }
        else { (((if v>0.0 {c+1} else {c}) as f32-o)/v,1.0/v.abs()) }
    };
    let (tx,dx)=axis(origin.x,d.x,p.x);
    let (ty,dy)=axis(origin.y,d.y,p.y);
    let (tz,dz)=axis(origin.z,d.z,p.z);
    let mut t=vec3(tx,ty,tz);
    let delta=vec3(dx,dy,dz);
    let mut normal=IVec3::ZERO;
    loop {
        if w.get(p)!=Block::Air { return Some(Hit{block:p,normal}); }
        let a=if t.x<=t.y && t.x<=t.z {0} else if t.y<=t.z {1} else {2};
        if t[a]>reach { return None; }
        p[a]+=step[a]; t[a]+=delta[a];
        normal=IVec3::ZERO; normal[a]=-step[a];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn generation_is_repeatable() {
        let a=World::generate(42); let b=World::generate(42);
        assert_eq!(a.blocks,b.blocks);
        assert_ne!(a.blocks,World::generate(43).blocks);
        assert_eq!(a.get(a.spawn().floor().as_ivec3()),Block::Air);
    }
    #[test] fn ray_hits_correct_face_and_respects_reach() {
        let mut w=World::empty(); w.set(ivec3(4,4,4),Block::Stone);
        let o=vec3(1.5,4.5,4.5);
        let hit=raycast(&w,o,Vec3::X,5.0).unwrap();
        assert_eq!(hit.block,ivec3(4,4,4));
        assert_eq!(hit.normal,ivec3(-1,0,0));
        assert!(raycast(&w,o,Vec3::X,2.0).is_none());
    }
    #[test] fn writes_are_bounded() {
        let mut w=World::empty();
        assert!(!w.set(ivec3(-1,0,0),Block::Stone));
        assert!(w.set(ivec3(0,0,0),Block::Stone));
        assert!(!w.set(ivec3(0,0,0),Block::Stone));
    }
}
