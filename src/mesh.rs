use macroquad::{models::{Mesh,Vertex},prelude::*};
use crate::world::{Block,World,CHUNK,HEIGHT,hash,ChunkKey,StreamChanges,neighbors};
use std::collections::{HashMap,HashSet};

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
fn empty_mesh()->Mesh { Mesh{vertices:Vec::new(),indices:Vec::new(),texture:None} }

pub struct ChunkMeshes { chunks: HashMap<ChunkKey,Vec<Mesh>> }
impl ChunkMeshes {
    pub fn new(w:&World)->Self {
        let mut s=Self { chunks:HashMap::new() };
        for (x,z) in w.keys() {s.rebuild(w,x,z);}
        s
    }
    fn rebuild(&mut self,w:&World,cx:i32,cz:i32) {
        if !w.loaded((cx,cz)) { self.chunks.remove(&(cx,cz)); return; }
        let mut result=Vec::new();
        let mut mesh=empty_mesh();
        for z in cz*CHUNK..(cz+1)*CHUNK {
            for x in cx*CHUNK..(cx+1)*CHUNK {
                for y in 0..HEIGHT {
                    let p=ivec3(x,y,z); let block=w.get(p);
                    if block==Block::Air { continue; }
                    for (f,(n,corners,shade)) in FACES.iter().enumerate() {
                        if y==0 && f==3 { continue; }
                        if w.get(p+ivec3(n[0],n[1],n[2]))!=Block::Air { continue; }
                        if mesh.indices.len()>=MAX_FACES*6 {
                            result.push(std::mem::replace(&mut mesh,empty_mesh()));
                        }
                        let base=mesh.vertices.len() as u16;
                        let c=block.color(f);
                        let variance=0.91+0.13*(hash(x+y*131,z,f as u32)%101) as f32/100.0;
                        let s=*shade*variance;
                        let c=Color::new((c.r*s).min(1.),(c.g*s).min(1.),(c.b*s).min(1.),1.);
                        for v in corners {
                            mesh.vertices.push(Vertex::new(x as f32+v[0],y as f32+v[1],z as f32+v[2],0.,0.,c));
                        }
                        mesh.indices.extend_from_slice(&[base,base+1,base+2,base,base+2,base+3]);
                    }
                }
            }
        }
        if !mesh.indices.is_empty() { result.push(mesh); }
        self.chunks.insert((cx,cz),result);
    }
    pub fn changed(&mut self,w:&World,p:IVec3) {
        let cx=p.x.div_euclid(CHUNK); let cz=p.z.div_euclid(CHUNK);
        self.rebuild(w,cx,cz);
        if p.x.rem_euclid(CHUNK)==0 { self.rebuild(w,cx-1,cz); }
        if p.x.rem_euclid(CHUNK)==CHUNK-1 { self.rebuild(w,cx+1,cz); }
        if p.z.rem_euclid(CHUNK)==0 { self.rebuild(w,cx,cz-1); }
        if p.z.rem_euclid(CHUNK)==CHUNK-1 { self.rebuild(w,cx,cz+1); }
    }
    pub fn sync(&mut self,w:&World,changes:StreamChanges) {
        let mut dirty=HashSet::new();
        for k in changes.removed {
            self.chunks.remove(&k);
            dirty.extend(neighbors(k));
        }
        for k in changes.added {
            dirty.insert(k);
            dirty.extend(neighbors(k));
        }
        for (x,z) in dirty {if w.loaded((x,z)){self.rebuild(w,x,z);}}
    }
    pub fn draw(&self) {
        for chunk in self.chunks.values() { for mesh in chunk { draw_mesh(mesh); } }
    }
}
