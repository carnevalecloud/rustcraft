use macroquad::prelude::*;

use std::collections::HashMap;

pub const HEIGHT: i32 = 96;
pub const SEA_LEVEL:i32=28;
pub const WATER_SURFACE:f32=0.92;
pub const CHUNK: i32 = 16;
pub const RADIUS: i32 = 4;
pub const DEFAULT_VIEW:i32=80;
pub const MIN_VIEW:i32=8;
pub const MAX_VIEW:i32=128;
pub type ChunkKey = (i32,i32);
pub fn chunk_key(x:i32,z:i32)->ChunkKey { (x.div_euclid(CHUNK),z.div_euclid(CHUNK)) }
pub fn neighbors((x,z):ChunkKey)->[ChunkKey;4] { [(x-1,z),(x+1,z),(x,z-1),(x,z+1)] }
pub fn distance(a:ChunkKey,b:ChunkKey)->i32 { (a.0-b.0).abs().max((a.1-b.1).abs()) }

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum Block { Air, Grass, Dirt, Stone, Log, Leaves, Planks, Sand, Snow, Water, CraftingTable, CoalOre, IronOre, GoldOre, DiamondOre, Furnace }

pub const HOTBAR: [Block; 8] = [Block::Grass, Block::Dirt, Block::Stone, Block::Log, Block::Leaves, Block::Planks, Block::Sand, Block::Snow];

impl Block {
    pub fn is_solid(self)->bool { !matches!(self,Self::Air|Self::Water) }
    pub fn name(self) -> &'static str {
        match self {
            Self::Air => "Air", Self::Grass => "Grass", Self::Dirt => "Dirt",
            Self::Stone => "Stone", Self::Log => "Log", Self::Leaves => "Leaves", Self::Planks => "Planks", Self::Sand => "Sand", Self::Snow => "Snow", Self::Water => "Water", Self::CraftingTable => "Crafting table", Self::CoalOre => "Coal ore", Self::IronOre => "Iron ore", Self::GoldOre => "Gold ore", Self::DiamondOre => "Diamond ore", Self::Furnace => "Furnace",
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
            Self::Sand => (218,199,145),
            Self::Snow => (231,240,244),
            Self::Water => (46,116,179),
            Self::CraftingTable => (155,106,58), Self::CoalOre => (80,83,85), Self::IronOre => (177,139,116), Self::GoldOre => (201,167,60), Self::DiamondOre => (72,190,191), Self::Furnace => (102,105,108),
        };
        Color::from_rgba(r,g,b,255)
    }
}

#[derive(Clone,Debug,PartialEq,Eq)]
struct Chunk { blocks: Vec<Block>, elevation:Vec<i32> }
impl Chunk {
    fn empty()->Self { Self{blocks:vec![Block::Air;(CHUNK*CHUNK*HEIGHT) as usize],elevation:vec![-1;(CHUNK*CHUNK) as usize]} }
    fn column(x:i32,z:i32)->usize{(x.rem_euclid(CHUNK)+CHUNK*z.rem_euclid(CHUNK)) as usize}
    fn index(p:IVec3)->usize { (p.x.rem_euclid(CHUNK)+CHUNK*(p.z.rem_euclid(CHUNK)+CHUNK*p.y)) as usize }
    fn get(&self,p:IVec3)->Block { self.blocks[Self::index(p)] }
    fn set(&mut self,p:IVec3,b:Block) { let i=Self::index(p); self.blocks[i]=b; }
}

pub struct World {
    seed:u32,
    generator:u32,
    chunks:HashMap<ChunkKey,Chunk>,
    // Sparse modifications survive unloading, independently of generated terrain.
    edits:HashMap<ChunkKey,HashMap<IVec3,Block>>,
}
#[derive(Default)]
pub struct StreamChanges { pub added:Vec<ChunkKey>, pub removed:Vec<ChunkKey> }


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

fn climate(x:i32,z:i32,seed:u32)->(f32,f32) {
    (noise(x as f32/95.,z as f32/95.,seed.wrapping_add(70)),
     noise(x as f32/120.,z as f32/120.,seed.wrapping_add(71)))
}
pub fn terrain_height(x:i32,z:i32,seed:u32)->i32 {terrain_elevation(x,z,seed) as i32}
pub fn terrain_elevation(x:i32,z:i32,seed:u32)->f32 {
    let (mountain,_)=climate(x,z,seed);
    let ridge=((mountain-0.42).max(0.)*2.0).powi(2);
    let xf=x as f32;let zf=z as f32;
    let continent=noise(xf/150.,zf/150.,seed.wrapping_add(101));
    let coast=(continent-0.43)*62.;
    let land=SEA_LEVEL as f32+coast+9.*(noise(xf/38.,zf/38.,seed)-0.35)
        +5.*noise(xf/10.,zf/10.,seed.wrapping_add(1))
        +ridge*40.*noise(xf/32.,zf/32.,seed.wrapping_add(2))*((continent-0.4)*5.).clamp(0.,1.);
    // A warped contour field creates continuous meandering lowland channels.
    let warp=(noise(xf/39.,zf/39.,seed.wrapping_add(103))-0.5)*23.;
    let channel=(noise((xf+warp)/86.,(zf-warp)/86.,seed.wrapping_add(104))-0.5).abs();
    let river=((0.075-channel)/0.075).clamp(0.,1.);
    let river=river*river*(3.-2.*river);
    let carved=land+(land.min(SEA_LEVEL as f32-3.)-land)*river;
    // Keep the original spawn on dry land, fading naturally into surrounding terrain.
    let r=(xf*xf+zf*zf).sqrt();
    let spawn_weight=(1.-r/22.).clamp(0.,1.);
    let h=carved+(carved.max((SEA_LEVEL+5) as f32)-carved)*spawn_weight;
    h.clamp(5.,(HEIGHT-9) as f32)
}
pub fn surface(x:i32,z:i32,h:i32,seed:u32)->Block {
    let (_,moisture)=climate(x,z,seed);
    if h<=SEA_LEVEL+2 { Block::Sand }
    else if h>=57 { Block::Snow }
    else if moisture<0.30 && h<44 { Block::Sand }
    else { Block::Grass }
}
fn noise3(x:f32,y:f32,z:f32,seed:u32)->f32 {
    let i=x.floor() as i32; let j=y.floor() as i32; let k=z.floor() as i32;
    let smooth=|v:f32|v*v*(3.-2.*v);
    let u=smooth(x-i as f32); let v=smooth(y-j as f32); let t=smooth(z-k as f32);
    let layer=|dy:i32| {
        let s=seed ^ ((j+dy) as u32).wrapping_mul(0x9e3779b9);
        let h=|dx,dz|hash(i+dx,k+dz,s) as f32/u32::MAX as f32;
        let a=h(0,0)*(1.-u)+h(1,0)*u;
        let b=h(0,1)*(1.-u)+h(1,1)*u;
        a*(1.-t)+b*t
    };
    layer(0)*(1.-v)+layer(1)*v
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TreeKind{Oak,Birch,Pine,Legacy}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Tree{pub x:i32,pub z:i32,pub ground:i32,pub height:i32,pub radius:i32,pub kind:TreeKind,pub pattern:u32}
// Shared deterministic anchors for both full voxel generation and distant forest meshes.
// The bounds are half-open and refer to tree trunks, not canopy extents.
pub fn trees_in_rect(x0:i32,z0:i32,x1:i32,z1:i32,seed:u32,generator:u32)->Vec<Tree>{
    let mut result=Vec::new();
    let grid=if generator>=8{6}else{5};
    for gz in (z0-3).div_euclid(grid)..=(z1+2).div_euclid(grid){
        for gx in (x0-3).div_euclid(grid)..=(x1+2).div_euclid(grid){
            let (ax,az)=(gx*grid,gz*grid);
            let n=hash(ax,az,seed.wrapping_add(30));
            let jitter=if generator>=8{5}else{3};
            let x=ax+((n>>8)%jitter) as i32-(jitter/2) as i32;
            let z=az+((n>>12)%jitter) as i32-(jitter/2) as i32;
            if x<x0||x>=x1||z<z0||z>=z1||(x.abs()<5&&z.abs()<5){continue;}
            let (_,wet)=climate(x,z,seed);
            if generator<8{
                if n%(if wet>0.60{2}else{5})!=0{continue;}
                let h=terrain_height(x,z,seed);
                if surface(x,z,h,seed)==Block::Grass{
                    result.push(Tree{x,z,ground:h,height:4+((n>>16)%2) as i32,radius:2,kind:TreeKind::Legacy,pattern:n});
                }
                continue;
            }
            // Forest density varies in large coherent groves, interspersed with meadows.
            let forest=noise(x as f32/58.,z as f32/58.,seed.wrapping_add(310));
            let density=(0.07+wet*0.21+(forest-0.35).max(0.)*1.15).clamp(0.08,0.78);
            if (n%1000) as f32>=density*1000.{continue;}
            let h=terrain_height(x,z,seed);
            let top=surface(x,z,h,seed);
            if top!=Block::Grass&&!(top==Block::Snow&&h<72){continue;}
            let slope=[(1,0),(-1,0),(0,1),(0,-1)].into_iter()
                .map(|(dx,dz)|(terrain_height(x+dx,z+dz,seed)-h).abs()).max().unwrap_or(0);
            if slope>2{continue;}
            let kind=if top==Block::Snow||h>49||((n>>20)%7==0){TreeKind::Pine}
                else if (n>>17)%4==0{TreeKind::Birch}else{TreeKind::Oak};
            let height=match kind{TreeKind::Oak=>5+((n>>24)%4) as i32,TreeKind::Birch=>7+((n>>24)%4) as i32,TreeKind::Pine=>9+((n>>24)%5) as i32,TreeKind::Legacy=>4};
            let height=height.min(HEIGHT-h-4);
            if height<4{continue;}
            let radius=match kind{TreeKind::Oak=>3+((n>>29)%2) as i32,TreeKind::Birch=>2,TreeKind::Pine=>3,TreeKind::Legacy=>2};
            result.push(Tree{x,z,ground:h,height,radius,kind,pattern:n});
        }
    }
    result
}
impl Tree{
    pub fn foliage_tint(self)->[f32;3]{
        match self.kind{TreeKind::Oak=>[0.98,1.04,0.88],TreeKind::Birch=>[1.16,1.12,0.85],TreeKind::Pine=>[0.72,0.89,1.02],TreeKind::Legacy=>[1.,1.,1.]}
    }
    fn foliage(self,mut put:impl FnMut(IVec3,Block)){
        let top=self.ground+self.height;
        let x=self.x;let z=self.z;let r=self.radius;
        match self.kind{
            TreeKind::Oak|TreeKind::Birch=>{
                let depth=if self.kind==TreeKind::Oak{3}else{4};
                for dy in -depth..=2{
                    let rr=if dy==2{1}else if dy==1{r-1}else if dy== -depth{r-1}else{r};
                    let ox=if dy>=0&&self.pattern&1!=0{1}else{0};
                    let oz=if dy<0&&self.pattern&2!=0{-1}else{0};
                    for dz in -rr..=rr{for dx in -rr..=rr{
                        let d=dx*dx+dz*dz;
                        if d>rr*rr+1{continue;}
                        let edge=d>=rr*rr-1;
                        if edge&&hash(x+dx, z+dz,self.pattern.wrapping_add(dy as u32))%4==0{continue;}
                        put(ivec3(x+dx+ox,top+dy,z+dz+oz),Block::Leaves);
                    }}
                }
            }
            TreeKind::Pine=>{
                // Alternating whorls give conifers a pointed, stepped silhouette.
                let start=self.ground+3;
                for y in start..=top+2{
                    let d=top+2-y;
                    let maxr=(1+d/3).min(r);
                    let rr=if d==0{0}else if d%3==1{(maxr-1).max(1)}else{maxr};
                    for dz in -rr..=rr{for dx in -rr..=rr{
                        if dx.abs()+dz.abs()>rr+rr/2{continue;}
                        put(ivec3(x+dx,y,z+dz),Block::Leaves);
                    }}
                }
            }
            TreeKind::Legacy=>{}
        }
        for y in self.ground+1..=top{put(ivec3(x,y,z),Block::Log);}
        if self.kind==TreeKind::Oak{
            for (i,(dx,dz)) in [(1,0),(-1,0),(0,1),(0,-1)].into_iter().enumerate(){
                if (self.pattern>>(i+3))&1==0{continue;}
                let y=top-2-(i as i32%2);
                for d in 1..=self.radius-1{put(ivec3(x+dx*d,y+d/2,z+dz*d),Block::Log);}
            }
        }
    }
}
fn make_chunk(key:ChunkKey,seed:u32)->Chunk {make_versioned_chunk(key,seed,8)}
fn make_versioned_chunk(key:ChunkKey,seed:u32,generator:u32)->Chunk {
    let mut c=Chunk::empty();
    let (x0,z0)=(key.0*CHUNK,key.1*CHUNK);
    for z in z0..z0+CHUNK { for x in x0..x0+CHUNK {
        let elevation=terrain_elevation(x,z,seed);
        let h=elevation as i32;
        c.elevation[Chunk::column(x,z)]=(elevation*256.).floor() as i32;
        let top=surface(x,z,h,seed);
        for y in 0..=h {
            // Connected noise bands form winding caves. Keep the floor and most surfaces intact.
            if y>2 && y<h-2 {
                let a=noise3(x as f32/17.,y as f32/10.,z as f32/17.,seed.wrapping_add(80));
                let b=noise3(x as f32/28.,y as f32/15.,z as f32/28.,seed.wrapping_add(81));
                if (a-0.5).abs()<0.105 && b>0.53 { continue; }
            }
            let b=if y==h {top} else if y>=h-3 {if top==Block::Sand {Block::Sand}else{Block::Dirt}}else{Block::Stone};
            let b=if generator>=6 && b==Block::Stone && y>0 {
                let n=hash(x.div_euclid(2),z.div_euclid(2),seed.wrapping_add((y.div_euclid(2) as u32).wrapping_mul(7919)));
                if y<12 && n%211==0 {Block::DiamondOre}
                else if y<21 && n%89==0 {Block::GoldOre}
                else if y<42 && n%29==0 {Block::IronOre}
                else if n%17==0 {Block::CoalOre}
                else{b}
            }else{b};
            c.set(ivec3(x,y,z),b);
        }
        for y in h+1..=SEA_LEVEL {c.set(ivec3(x,y,z),Block::Water);}
    }}
    if generator>=8{
        // Collect the entire canopy footprint before clipping to the owning chunk.
        // Trunks take priority over foliage, independent of chunk loading order.
        let trees=trees_in_rect(x0-5,z0-5,x0+CHUNK+5,z0+CHUNK+5,seed,generator);
        for tree in trees{
            tree.foliage(|p,b|{
                if chunk_key(p.x,p.z)!=key||!World::inside(p){return;}
                let current=c.get(p);
                if current==Block::Air||(b==Block::Log&&current==Block::Leaves){c.set(p,b);}
            });
        }
        return c;
    }
    // Preserve the original tree generator in existing saves.
    for gz in (z0-4).div_euclid(5)..=(z0+CHUNK+3).div_euclid(5) {
        for gx in (x0-4).div_euclid(5)..=(x0+CHUNK+3).div_euclid(5) {
            let (ax,az)=(gx*5,gz*5);
            let n=hash(ax,az,seed.wrapping_add(30));
            let x=ax+((n>>8)%3) as i32-1;
            let z=az+((n>>12)%3) as i32-1;
            let (_,wet)=climate(x,z,seed);
            if n%(if wet>0.60 {2}else{5})!=0 || (x.abs()<5&&z.abs()<5) {continue;}
            let h=terrain_height(x,z,seed);
            if surface(x,z,h,seed)!=Block::Grass {continue;}
            let top=h+4+((n>>16)%2) as i32;
            for dy in -2i32..=1 { for dz in -2i32..=2 { for dx in -2i32..=2 {
                let p=ivec3(x+dx,top+dy,z+dz);
                let radius=if dy==1 {1}else{2};
                if chunk_key(p.x,p.z)==key && World::inside(p) && dx.abs()<=radius && dz.abs()<=radius && dx.abs()+dz.abs()<=radius+1 && c.get(p)==Block::Air {c.set(p,Block::Leaves);}
            }}}
            if chunk_key(x,z)==key {for y in h+1..=top {c.set(ivec3(x,y,z),Block::Log);}}
        }
    }
    c
}

impl World {
    pub fn seed(&self)->u32 {self.seed}
    pub fn generator(&self)->u32 {self.generator}
    pub fn smooth(&self)->bool{self.generator>=9}
    pub fn edits(&self)->impl Iterator<Item=(IVec3,Block)>+'_ {
        self.edits.values().flat_map(|chunk|chunk.iter().map(|(&p,&b)|(p,b)))
    }
    pub fn restore(seed:u32,generator:u32,edits:impl IntoIterator<Item=(IVec3,Block)>,center:ChunkKey)->Self {
        let mut w=Self{seed,generator,..Self::empty()};
        for (p,b) in edits {
            if Self::inside(p){w.edits.entry(chunk_key(p.x,p.z)).or_default().insert(p,b);}
        }
        w.ensure_near(center);
        w
    }
    pub fn empty()->Self {
        Self{seed:0,generator:8,chunks:HashMap::new(),edits:HashMap::new()}
    }
    pub fn generate(seed:u32)->Self {Self::generate_style(seed,false)}
    pub fn generate_style(seed:u32,smooth:bool)->Self {
        let mut w=Self{seed,generator:if smooth{9}else{8},..Self::empty()};
        w.ensure_near((0,0));
        w
    }
    fn load(&mut self,key:ChunkKey)->bool {
        if self.chunks.contains_key(&key) {return false;}
        let mut chunk=make_versioned_chunk(key,self.seed,self.generator);
        if let Some(edits)=self.edits.get(&key) {for (&p,&b) in edits {chunk.set(p,b);}}
        self.chunks.insert(key,chunk);
        true
    }
    pub fn ensure_near(&mut self,center:ChunkKey) {
        for z in center.1-1..=center.1+1 {for x in center.0-1..=center.0+1 {self.load((x,z));}}
    }
    pub fn keys(&self)->impl Iterator<Item=ChunkKey>+'_ {self.chunks.keys().copied()}
    pub fn loaded(&self,key:ChunkKey)->bool {self.chunks.contains_key(&key)}
    pub fn count(&self)->usize {self.chunks.len()}
    pub fn stream(&mut self,center:ChunkKey)->StreamChanges {
        let mut changes=StreamChanges::default();
        self.chunks.retain(|&k,_| {
            let keep=distance(k,center)<=RADIUS+1;
            if !keep {changes.removed.push(k);}
            keep
        });
        let mut missing=Vec::new();
        for z in center.1-RADIUS..=center.1+RADIUS {for x in center.0-RADIUS..=center.0+RADIUS {
            if !self.loaded((x,z)){missing.push((x,z));}
        }}
        missing.sort_unstable_by_key(|&k| (distance(k,center),(k.0-center.0).abs()+(k.1-center.1).abs(),k));
        // One new chunk per frame keeps streaming work bounded.
        if let Some(&k)=missing.first() {self.load(k);changes.added.push(k);}
        changes
    }
    pub fn inside(p:IVec3)->bool {p.y>=0&&p.y<HEIGHT}
    pub fn get(&self,p:IVec3)->Block {
        if !Self::inside(p){return Block::Air;}
        self.chunks.get(&chunk_key(p.x,p.z)).map(|c|c.get(p)).unwrap_or(Block::Air)
    }
    pub fn set(&mut self,p:IVec3,b:Block)->bool {
        if !Self::inside(p) {return false;}
        let key=chunk_key(p.x,p.z);
        let Some(c)=self.chunks.get_mut(&key) else {return false;};
        if c.get(p)==b{return false;}
        c.set(p,b);self.edits.entry(key).or_default().insert(p,b);true
    }
    pub fn surface_sample(&self,p:IVec3)->Option<f32>{
        let c=self.chunks.get(&chunk_key(p.x,p.z))?;
        let e=c.elevation[Chunk::column(p.x,p.z)];
        if e<0{return None;}
        let h=e/256;
        if p.y!=h&&p.y!=h+1{return None;}
        Some(e as f32/256.-p.y as f32)
    }
    pub fn solid(&self,p:IVec3)->bool {
        p.y<0 || !self.loaded(chunk_key(p.x,p.z)) || self.get(p).is_solid()
    }
    pub fn submerged(&self,position:Vec3)->bool {
        let p=position.floor().as_ivec3();
        self.get(p)==Block::Water&&(self.get(p+IVec3::Y)==Block::Water||position.y-(p.y as f32)<WATER_SURFACE)
    }
    pub fn spawn(&self)->Vec3 {
        let y=(0..HEIGHT).rev().find(|&y|self.get(ivec3(0,y,0))!=Block::Air).unwrap_or(0);
        vec3(0.5,y as f32+if self.smooth(){1.55}else{1.01},0.5)
    }
    #[cfg(test)]
    pub fn blank_chunk(&mut self,key:ChunkKey){self.chunks.insert(key,Chunk::empty());}
}

#[derive(Clone, Copy, Debug)]
pub struct Hit { pub block: IVec3, pub normal: IVec3 }

pub fn raycast(w: &World, origin: Vec3, direction: Vec3, reach: f32) -> Option<Hit> {
    if w.smooth(){return crate::terrain::pick(w,origin,direction,reach);}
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
        if w.get(p).is_solid() { return Some(Hit{block:p,normal}); }
        let a=if t.x<=t.y && t.x<=t.z {0} else if t.y<=t.z {1} else {2};
        if t[a]>reach { return None; }
        p[a]+=step[a]; t[a]+=delta[a];
        normal=IVec3::ZERO; normal[a]=-step[a];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn tree_anchors_are_partition_independent(){
        let all=trees_in_rect(-32,-32,32,32,42,8);
        let mut split=trees_in_rect(-32,-32,0,32,42,8);
        split.extend(trees_in_rect(0,-32,32,32,42,8));
        let mut a=all;let key=|t:&Tree|(t.x,t.z);
        a.sort_unstable_by_key(key);split.sort_unstable_by_key(key);
        assert_eq!(a,split);
    }
    #[test] fn tree_geometry_varies_and_stays_bounded(){
        for kind in [TreeKind::Oak,TreeKind::Birch,TreeKind::Pine]{
            let t=Tree{x:0,z:0,ground:33,height:10,radius:3,kind,pattern:23};
            let mut blocks=Vec::new();t.foliage(|p,b|blocks.push((p,b)));
            assert!(blocks.iter().any(|(p,b)|p.y==34&&*b==Block::Log));
            assert!(blocks.iter().any(|(p,b)|p.y>43&&*b==Block::Leaves));
            assert!(blocks.iter().all(|(p,_)|p.y>33&&p.y<HEIGHT&&p.x.abs()<=5&&p.z.abs()<=5));
        }
    }
    #[test] fn generation_is_repeatable() {
        assert_eq!(make_chunk((-2,3),42),make_chunk((-2,3),42));
        assert_ne!(make_chunk((-2,3),42),make_chunk((-2,3),43));
        let w=World::generate(42);
        assert_eq!(w.get(w.spawn().floor().as_ivec3()),Block::Air);
    }
    #[test] fn water_is_not_a_solid_or_ray_target() {
        let mut w=World::empty();w.blank_chunk((0,0));
        w.set(ivec3(3,4,4),Block::Water);w.set(ivec3(4,4,4),Block::Stone);
        assert!(!w.solid(ivec3(3,4,4)));
        assert!(w.submerged(vec3(3.5,4.5,4.5)));
        assert!(!w.submerged(vec3(3.5,4.98,4.5)));
        assert_eq!(raycast(&w,vec3(2.5,4.5,4.5),Vec3::X,5.).unwrap().block,ivec3(4,4,4));
    }
    #[test] fn water_fills_low_columns() {
        let seed=42;let mut found=false;
        'search: for z in (-512..=512).step_by(16) {for x in (-512..=512).step_by(16) {
            let h=terrain_height(x,z,seed);
            if h<SEA_LEVEL-1 {
                let c=make_chunk(chunk_key(x,z),seed);
                assert_eq!(c.get(ivec3(x,SEA_LEVEL,z)),Block::Water);
                assert_eq!(c.get(ivec3(x,h,z)),Block::Sand);
                found=true;break 'search;
            }
        }}
        assert!(found);
        assert!(terrain_height(0,0,seed)>SEA_LEVEL);
    }
    #[test] fn signed_chunk_coordinates() {
        assert_eq!(chunk_key(-1,-16),(-1,-1));
        assert_eq!(chunk_key(-17,16),(-2,1));
        let mut w=World::empty();w.blank_chunk((-1,-1));
        assert!(w.set(ivec3(-1,5,-1),Block::Planks));
        assert_eq!(w.get(ivec3(-1,5,-1)),Block::Planks);
    }
    #[test] fn ray_hits_correct_face_and_respects_reach() {
        let mut w=World::empty(); w.blank_chunk((0,0));w.set(ivec3(4,4,4),Block::Stone);
        let o=vec3(1.5,4.5,4.5);
        let hit=raycast(&w,o,Vec3::X,5.0).unwrap();
        assert_eq!(hit.block,ivec3(4,4,4));assert_eq!(hit.normal,ivec3(-1,0,0));
        assert!(raycast(&w,o,Vec3::X,2.0).is_none());
    }
    #[test] fn edits_survive_unloading() {
        let mut w=World::generate(42);
        let p=ivec3(1,0,1);assert!(w.set(p,Block::Planks));
        w.stream((20,20));assert!(!w.loaded((0,0)));
        w.ensure_near((0,0));assert_eq!(w.get(p),Block::Planks);
    }
    #[test] fn stream_budget_and_safe_boundary() {
        let mut w=World::generate(42);
        assert_eq!(w.count(),9);
        assert_eq!(w.stream((0,0)).added.len(),1);
        assert_eq!(w.count(),10);
        assert!(w.solid(ivec3(500,90,500)));
        assert!(!w.set(ivec3(0,HEIGHT,0),Block::Stone));
    }
}
