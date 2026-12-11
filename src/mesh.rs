use macroquad::{models::{Mesh,Vertex},prelude::*};
use crate::world::{Block,World,CHUNK,CHUNKS,HEIGHT,hash};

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

pub struct ChunkMeshes { chunks: Vec<Vec<Mesh>> }
impl ChunkMeshes {
    pub fn new(w:&World)->Self {
        let mut s=Self { chunks:(0..CHUNKS*CHUNKS).map(|_|Vec::new()).collect() };
        for z in 0..CHUNKS { for x in 0..CHUNKS { s.rebuild(w,x,z); } }
        s
    }
    fn rebuild(&mut self,w:&World,cx:i32,cz:i32) {
        if cx<0 || cz<0 || cx>=CHUNKS || cz>=CHUNKS { return; }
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
        self.chunks[(cx+cz*CHUNKS) as usize]=result;
    }
    pub fn changed(&mut self,w:&World,p:IVec3) {
        let cx=p.x/CHUNK; let cz=p.z/CHUNK;
        self.rebuild(w,cx,cz);
        if p.x%CHUNK==0 { self.rebuild(w,cx-1,cz); }
        if p.x%CHUNK==CHUNK-1 { self.rebuild(w,cx+1,cz); }
        if p.z%CHUNK==0 { self.rebuild(w,cx,cz-1); }
        if p.z%CHUNK==CHUNK-1 { self.rebuild(w,cx,cz+1); }
    }
    pub fn draw(&self) {
        for chunk in &self.chunks { for mesh in chunk { draw_mesh(mesh); } }
    }
}
