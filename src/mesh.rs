use macroquad::{models::{Mesh,Vertex},prelude::*};
use crate::world::{Block,World,CHUNK,HEIGHT,hash,ChunkKey,StreamChanges};
use std::collections::{HashMap,HashSet};
use crate::visual::Atlas;

// Counterclockwise when viewed from outside each cube.
const FACES: [([i32;3],[[f32;3];4],f32);6]=[
    ([1,0,0],[[1.,0.,1.],[1.,0.,0.],[1.,1.,0.],[1.,1.,1.]],0.79),
    ([-1,0,0],[[0.,0.,0.],[0.,0.,1.],[0.,1.,1.],[0.,1.,0.]],0.86),
    ([0,1,0],[[0.,1.,1.],[1.,1.,1.],[1.,1.,0.],[0.,1.,0.]],1.0),
    ([0,-1,0],[[0.,0.,0.],[1.,0.,0.],[1.,0.,1.],[0.,0.,1.]],0.53),
    ([0,0,1],[[0.,0.,1.],[1.,0.,1.],[1.,1.,1.],[0.,1.,1.]],0.92),
    ([0,0,-1],[[1.,0.,0.],[0.,0.,0.],[0.,1.,0.],[1.,1.,0.]],0.71),
];

// Stay under Macroquad's default 5000-index draw-call capacity.
const MAX_FACES: usize=750;
fn empty_mesh(texture:&Texture2D)->Mesh { Mesh{vertices:Vec::new(),indices:Vec::new(),texture:Some(texture.clone())} }
fn adjacent((x,z):ChunkKey)->impl Iterator<Item=ChunkKey> {
    (-1..=1).flat_map(move |dz|(-1..=1).map(move |dx|(x+dx,z+dz)))
}
fn ao(w:&World,p:IVec3,n:IVec3,v:[f32;3])->u8 {
    let mut tangent=[IVec3::ZERO;2];let mut i=0;
    for axis in 0..3 {
        if n[axis]==0 {tangent[i][axis]=if v[axis]<0.5 {-1}else{1};i+=1;}
    }
    let q=p+n;
    let a=w.get(q+tangent[0]).is_solid();
    let b=w.get(q+tangent[1]).is_solid();
    let c=w.get(q+tangent[0]+tangent[1]).is_solid();
    if a&&b {3}else{a as u8+b as u8+c as u8}
}

pub struct ChunkMeshes { chunks: HashMap<ChunkKey,Vec<Mesh>>, water:HashMap<ChunkKey,Vec<Mesh>>, pub atlas:Atlas }
impl ChunkMeshes {
    pub fn new(w:&World)->Self {
        let mut s=Self { chunks:HashMap::new(),water:HashMap::new(),atlas:Atlas::new() };
        for (x,z) in w.keys() {s.rebuild(w,x,z);}
        s
    }
    fn rebuild(&mut self,w:&World,cx:i32,cz:i32) {
        if !w.loaded((cx,cz)) { self.chunks.remove(&(cx,cz)); self.water.remove(&(cx,cz)); return; }
        let mut result=Vec::new();
        let mut mesh=empty_mesh(&self.atlas.texture);
        let mut water_result=Vec::new();let mut water_mesh=empty_mesh(&self.atlas.texture);
        for z in cz*CHUNK..(cz+1)*CHUNK {
            for x in cx*CHUNK..(cx+1)*CHUNK {
                for y in 0..HEIGHT {
                    let p=ivec3(x,y,z); let block=w.get(p);
                    if block==Block::Air { continue; }
                    for (f,(n,corners,shade)) in FACES.iter().enumerate() {
                        if y==0 && f==3 { continue; }
                        let adjacent=w.get(p+ivec3(n[0],n[1],n[2]));
                        if block==Block::Water {
                            if adjacent!=Block::Air {continue;}
                            if water_mesh.indices.len()>=MAX_FACES*6 {
                                water_result.push(std::mem::replace(&mut water_mesh,empty_mesh(&self.atlas.texture)));
                            }
                            let base=water_mesh.vertices.len() as u16;
                            for (i,v) in corners.iter().enumerate(){
                                let uv=Atlas::uv(block,f,i);
                                water_mesh.vertices.push(Vertex::new(x as f32+v[0],y as f32+v[1],z as f32+v[2],uv.x,uv.y,Color::new(*shade,*shade,*shade,0.64)));
                            }
                            water_mesh.indices.extend_from_slice(&[base,base+1,base+2,base,base+2,base+3]);
                            continue;
                        }
                        if adjacent.is_solid() {continue;}
                        if mesh.indices.len()>=MAX_FACES*6 {
                            result.push(std::mem::replace(&mut mesh,empty_mesh(&self.atlas.texture)));
                        }
                        let base=mesh.vertices.len() as u16;
                        let variance=0.94+0.06*(hash(x.wrapping_add(y*131),z,f as u32)%101) as f32/100.0;
                        let mut occ=[0u8;4];
                        for (i,v) in corners.iter().enumerate() {
                            occ[i]=ao(w,p,ivec3(n[0],n[1],n[2]),*v);
                            let s=*shade*variance*(1.-0.15*occ[i] as f32);
                            let uv=Atlas::uv(block,f,i);
                            mesh.vertices.push(Vertex::new(x as f32+v[0],y as f32+v[1],z as f32+v[2],uv.x,uv.y,Color::new(s,s,s,1.)));
                        }
                        if occ[0]+occ[2]>occ[1]+occ[3] {
                            mesh.indices.extend_from_slice(&[base,base+1,base+3,base+1,base+2,base+3]);
                        }else{
                            mesh.indices.extend_from_slice(&[base,base+1,base+2,base,base+2,base+3]);
                        }
                    }
                }
            }
        }
        if !mesh.indices.is_empty() { result.push(mesh); }
        self.chunks.insert((cx,cz),result);
        if !water_mesh.indices.is_empty(){water_result.push(water_mesh);}
        self.water.insert((cx,cz),water_result);
    }
    pub fn changed(&mut self,w:&World,p:IVec3) {
        let cx=p.x.div_euclid(CHUNK); let cz=p.z.div_euclid(CHUNK);
        let lx=p.x.rem_euclid(CHUNK);let lz=p.z.rem_euclid(CHUNK);
        let dx=if lx==0 {-1}else if lx==CHUNK-1 {1}else{0};
        let dz=if lz==0 {-1}else if lz==CHUNK-1 {1}else{0};
        for x in [0,dx].into_iter().collect::<HashSet<_>>() {
            for z in [0,dz].into_iter().collect::<HashSet<_>>() {self.rebuild(w,cx+x,cz+z);}
        }
    }
    pub fn sync(&mut self,w:&World,changes:StreamChanges) {
        let mut dirty=HashSet::new();
        for k in changes.removed {
            self.chunks.remove(&k);self.water.remove(&k);
            dirty.extend(adjacent(k));
        }
        for k in changes.added {
            dirty.insert(k);
            dirty.extend(adjacent(k));
        }
        for (x,z) in dirty {if w.loaded((x,z)){self.rebuild(w,x,z);}}
    }
    pub fn draw_water(&self,eye:Vec3) {
        let mut chunks:Vec<_>=self.water.iter().collect();
        let dist=|k:ChunkKey|{let x=(k.0*CHUNK+CHUNK/2) as f32-eye.x;let z=(k.1*CHUNK+CHUNK/2) as f32-eye.z;x*x+z*z};
        chunks.sort_unstable_by(|a,b|dist(*b.0).total_cmp(&dist(*a.0)));
        for (_,meshes) in chunks{for mesh in meshes{draw_mesh(mesh);}}
    }
    pub fn draw(&self) {
        for chunk in self.chunks.values() { for mesh in chunk { draw_mesh(mesh); } }
    }
}
