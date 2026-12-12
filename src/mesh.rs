use macroquad::{models::{Mesh,Vertex},prelude::*};
use crate::world::{Block,World,CHUNK,HEIGHT,SEA_LEVEL,WATER_SURFACE,hash,ChunkKey,StreamChanges,terrain_height,surface};
use std::collections::{HashMap,HashSet,VecDeque};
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
fn water_face_visible(face:usize,adjacent:Block,loaded:bool)->bool{
    // No hidden faces or fake walls at the streaming frontier; no underside.
    face!=3&&adjacent==Block::Air&&(face==2||loaded)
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

// Keep a small height cache around each detailed chunk. Opaque roofs block
// skylight, while leaf canopies soften it. This is an exposure approximation,
// not propagated light or a shadow map.
const SKY_PAD:i32=2;
const SKY_WIDTH:i32=CHUNK+SKY_PAD*2;
struct SkyColumns{origin:IVec2,opaque:Vec<i32>,canopy:Vec<i32>}
impl SkyColumns{
    fn new(w:&World,cx:i32,cz:i32)->Self{
        let origin=ivec2(cx*CHUNK-SKY_PAD,cz*CHUNK-SKY_PAD);
        let mut opaque=vec![-1;(SKY_WIDTH*SKY_WIDTH) as usize];
        let mut canopy=opaque.clone();
        for z in 0..SKY_WIDTH{for x in 0..SKY_WIDTH{
            let wx=origin.x+x;let wz=origin.y+z;
            let i=(x+z*SKY_WIDTH) as usize;
            if !w.loaded(crate::world::chunk_key(wx,wz)){
                opaque[i]=terrain_height(wx,wz,w.seed());continue;
            }
            for y in (0..HEIGHT).rev(){
                let b=w.get(ivec3(wx,y,wz));
                if b==Block::Leaves{canopy[i]=canopy[i].max(y);}
                else if b.is_solid(){opaque[i]=y;break;}
            }
        }}
        Self{origin,opaque,canopy}
    }
    fn at(&self,p:IVec3)->f32{
        let x=p.x-self.origin.x;let z=p.z-self.origin.y;
        if x<0||x>=SKY_WIDTH||z<0||z>=SKY_WIDTH{return 1.;}
        let i=(x+z*SKY_WIDTH) as usize;
        if p.y<=self.opaque[i]{0.035}
        else if p.y<=self.canopy[i]{0.52}
        else{1.}
    }
    fn exposure(&self,p:IVec3)->f32{
        // Neighboring open columns supply a little reflected daylight at cave mouths.
        let center=self.at(p);
        let sides=[IVec3::X,-IVec3::X,IVec3::Z,-IVec3::Z];
        let around=sides.iter().map(|&d|self.at(p+d)).sum::<f32>()*0.25;
        (center*0.82+around*0.18).clamp(0.035,1.)
    }
}
fn lit_vertex(x:f32,y:f32,z:f32,uv:Vec2,tint:Color,n:[i32;3],sky:f32)->Vertex{
    let mut vertex=Vertex::new(x,y,z,uv.x,uv.y,tint);
    // Macroquad exposes a Float4 normal attribute; w carries baked sky exposure.
    vertex.normal=vec4(n[0] as f32,n[1] as f32,n[2] as f32,sky);
    vertex
}

// Distant terrain is a coarse heightfield, not a full voxel simulation.
// Four-block near samples and eight-block far samples keep the horizon inexpensive.
const LOD_STEP:i32=4;
const LOD_BUDGET:usize=32;
const REGION:i32=8;
const FAR_STEP:i32=8;
const NEAR_REGIONS:i32=1;
const REGION_BUDGET:usize=4;
fn sample_height(x:i32,z:i32,step:i32,seed:u32)->(f32,Block){
    let sx=x+step/2;let sz=z+step/2;
    let h=terrain_height(sx,sz,seed);
    if h<SEA_LEVEL{(SEA_LEVEL as f32+WATER_SURFACE,Block::Water)}
    else{((h+1) as f32,surface(sx,sz,h,seed))}
}
// Preserve a fine border around each large region, so the near and far meshes
// share identical heights at their boundary. Coarse cell sides are split into
// four-block segments so adjacent fine cells cannot leave vertical cracks.
fn cell_step(x:i32,z:i32,far:bool)->i32{
    let width=REGION*CHUNK;
    let lx=x.rem_euclid(width);let lz=z.rem_euclid(width);
    if far&&lx>=FAR_STEP&&lz>=FAR_STEP&&lx<width-FAR_STEP&&lz<width-FAR_STEP{FAR_STEP}else{LOD_STEP}
}
fn cell_height(x:i32,z:i32,far:bool,seed:u32)->(f32,Block){
    let step=cell_step(x,z,far);
    sample_height(x.div_euclid(step)*step,z.div_euclid(step)*step,step,seed)
}
fn lod_meshes(key:ChunkKey,span:i32,seed:u32,atlas:&Atlas)->Vec<Mesh>{
    let mut result=Vec::new();let mut mesh=empty_mesh(&atlas.texture);
    let (x0,z0)=(key.0*CHUNK,key.1*CHUNK);
    let far=span>1;
    for z in (z0..z0+span*CHUNK).step_by(LOD_STEP as usize){
        for x in (x0..x0+span*CHUNK).step_by(LOD_STEP as usize){
            let step=cell_step(x,z,far);
            if x.rem_euclid(step)!=0||z.rem_euclid(step)!=0{continue;}
            let (top,block)=sample_height(x,z,step,seed);
            for (f,(n,corners,shade)) in FACES.iter().enumerate(){
                if f==3||(block==Block::Water&&f!=2){continue;}
                let segments=if f==2{1}else{step/LOD_STEP};
                for i in 0..segments{
                    let (xx,zz,width,depth)=if f==2{(x,z,step,step)}
                        else if n[0]!=0{(x,z+i*LOD_STEP,step,LOD_STEP)}
                        else{(x+i*LOD_STEP,z,LOD_STEP,step)};
                    let bottom=if f==2{top}else{
                        let nx=if n[0]>0{x+step}else if n[0]<0{x-1}else{xx};
                        let nz=if n[2]>0{z+step}else if n[2]<0{z-1}else{zz};
                        let (h,_)=cell_height(nx,nz,far,seed);
                        if h>=top{continue;}
                        h
                    };
                    if mesh.indices.len()>=MAX_FACES*6{result.push(std::mem::replace(&mut mesh,empty_mesh(&atlas.texture)));}
                    let base=mesh.vertices.len() as u16;
                    let material=if f!=2&&block!=Block::Sand{Block::Stone}else{block};
                    let s=*shade*0.96;
                    for (j,v) in corners.iter().enumerate(){
                        let uv=Atlas::uv(material,f,j);
                        let y=if f==2{top}else{bottom+(top-bottom)*v[1]};
                        mesh.vertices.push(lit_vertex(xx as f32+v[0]*width as f32,y,zz as f32+v[2]*depth as f32,uv,Color::new(s,s,s,1.),*n,1.));
                    }
                    mesh.indices.extend_from_slice(&[base,base+1,base+2,base,base+2,base+3]);
                }
            }
        }
    }
    if !mesh.indices.is_empty(){result.push(mesh);}
    result
}
fn in_view_radius(key:ChunkKey,center:ChunkKey,radius:i32)->bool{
    let dx=key.0 as i64-center.0 as i64;let dz=key.1 as i64-center.1 as i64;
    let r=radius as i64+2;dx.abs()<=r&&dz.abs()<=r&&dx*dx+dz*dz<=r*r
}
fn potentially_visible(key:ChunkKey,eye:Vec3,dir:Vec3,range:f32)->bool{
    // Conservative bounding sphere around the entire height of a chunk.
    let center=vec3((key.0*CHUNK+CHUNK/2) as f32,HEIGHT as f32/2.,(key.1*CHUNK+CHUNK/2) as f32);
    let delta=center-eye;
    let horizontal=vec2(delta.x,delta.z).length();
    horizontal<=range+32. && delta.dot(dir)>=-52.
}
fn region_key(k:ChunkKey)->ChunkKey{(k.0.div_euclid(REGION),k.1.div_euclid(REGION))}
fn region_origin(r:ChunkKey)->ChunkKey{(r.0*REGION,r.1*REGION)}
fn near_region(r:ChunkKey,center:ChunkKey)->bool{
    let c=region_key(center);
    (r.0 as i64-c.0 as i64).abs().max((r.1 as i64-c.1 as i64).abs())<=NEAR_REGIONS as i64
}
fn region_visible(r:ChunkKey,eye:Vec3,dir:Vec3,range:f32)->bool{
    let k=region_origin(r);
    let center=vec3((k.0*CHUNK+REGION*CHUNK/2) as f32,HEIGHT as f32/2.,(k.1*CHUNK+REGION*CHUNK/2) as f32);
    let delta=center-eye;
    vec2(delta.x,delta.z).length()<=range+128.&&delta.dot(dir)>=-104.
}
pub struct Horizon{
    chunks:HashMap<ChunkKey,Vec<Mesh>>,
    regions:HashMap<ChunkKey,Vec<Mesh>>,
    queue:VecDeque<ChunkKey>,
    region_queue:VecDeque<ChunkKey>,
    target:Option<(ChunkKey,i32)>,
}
impl Horizon{
    pub fn new()->Self{Self{chunks:HashMap::new(),regions:HashMap::new(),queue:VecDeque::new(),region_queue:VecDeque::new(),target:None}}
    pub fn update(&mut self,w:&World,atlas:&Atlas,center:ChunkKey,radius:i32){
        if self.target!=Some((center,radius)){
            self.target=Some((center,radius));
            let rc=region_key(center);
            let rr=(radius+REGION-1)/REGION+1;
            self.chunks.retain(|&k,_|near_region(region_key(k),center));
            self.regions.retain(|&r,_|in_view_radius(r,rc,rr+1));
            let mut missing=Vec::new();
            for rz in rc.1-NEAR_REGIONS..=rc.1+NEAR_REGIONS{
                for rx in rc.0-NEAR_REGIONS..=rc.0+NEAR_REGIONS{
                    let o=region_origin((rx,rz));
                    for z in o.1..o.1+REGION{for x in o.0..o.0+REGION{
                        let k=(x,z);
                        if in_view_radius(k,center,radius)&&!self.chunks.contains_key(&k){missing.push(k);}
                    }}
                }
            }
            missing.sort_unstable_by_key(|&(x,z)|{let dx=x-center.0;let dz=z-center.1;(dx*dx+dz*dz,x,z)});
            self.queue=missing.into();
            let mut regions=Vec::new();
            for z in rc.1-rr..=rc.1+rr{for x in rc.0-rr..=rc.0+rr{
                let r=(x,z);
                if in_view_radius(r,rc,rr)&&!self.regions.contains_key(&r){regions.push(r);}
            }}
            regions.sort_unstable_by_key(|&(x,z)|{let dx=x-rc.0;let dz=z-rc.1;(dx*dx+dz*dz,x,z)});
            self.region_queue=regions.into();
        }
        for _ in 0..LOD_BUDGET{
            let Some(k)=self.queue.pop_front() else{break;};
            self.chunks.insert(k,lod_meshes(k,1,w.seed(),atlas));
        }
        for _ in 0..REGION_BUDGET{
            let Some(r)=self.region_queue.pop_front() else{break;};
            self.regions.insert(r,lod_meshes(region_origin(r),REGION,w.seed(),atlas));
        }
    }
    pub fn count(&self)->usize{self.chunks.len()+self.regions.len()*((REGION*REGION) as usize)}
    pub fn draw(&self,full:&ChunkMeshes,eye:Vec3,dir:Vec3,range:f32){
        let Some((center,_))=self.target else{return;};
        for (&r,meshes) in &self.regions{
            if !near_region(r,center)&&region_visible(r,eye,dir,range){
                // The full-detail radius fits entirely within the near region grid.
                for m in meshes{draw_mesh(m);}
            }
        }
        for (&k,meshes) in &self.chunks{
            if !full.chunks.contains_key(&k)&&potentially_visible(k,eye,dir,range){for m in meshes{draw_mesh(m);}}
        }
    }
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
        let sky=SkyColumns::new(w,cx,cz);
        for z in cz*CHUNK..(cz+1)*CHUNK {
            for x in cx*CHUNK..(cx+1)*CHUNK {
                for y in 0..HEIGHT {
                    let p=ivec3(x,y,z); let block=w.get(p);
                    if block==Block::Air { continue; }
                    for (f,(n,corners,shade)) in FACES.iter().enumerate() {
                        if y==0 && f==3 { continue; }
                        let outside=p+ivec3(n[0],n[1],n[2]);
                        let adjacent=w.get(outside);
                        if block==Block::Water {
                            let above=w.get(p+IVec3::Y);
                            let neighbor=p+ivec3(n[0],n[1],n[2]);
                            if !water_face_visible(f,adjacent,w.loaded(crate::world::chunk_key(neighbor.x,neighbor.z))){continue;}
                            let exposure=sky.exposure(outside);
                            if water_mesh.indices.len()>=MAX_FACES*6 {
                                water_result.push(std::mem::replace(&mut water_mesh,empty_mesh(&self.atlas.texture)));
                            }
                            let base=water_mesh.vertices.len() as u16;
                            for (i,v) in corners.iter().enumerate(){
                                let uv=Atlas::uv(block,f,i);
                                let height=if above==Block::Water{v[1]}else{v[1]*WATER_SURFACE};
                                water_mesh.vertices.push(lit_vertex(x as f32+v[0],y as f32+height,z as f32+v[2],uv,Color::new(*shade,*shade,*shade,0.64),*n,exposure));
                            }
                            water_mesh.indices.extend_from_slice(&[base,base+1,base+2,base,base+2,base+3]);
                            continue;
                        }
                        if adjacent.is_solid() {continue;}
                        let exposure=sky.exposure(outside);
                        if mesh.indices.len()>=MAX_FACES*6 {
                            result.push(std::mem::replace(&mut mesh,empty_mesh(&self.atlas.texture)));
                        }
                        let base=mesh.vertices.len() as u16;
                        let variance=0.94+0.06*(hash(x.wrapping_add(y*131),z,f as u32)%101) as f32/100.0;
                        let mut occ=[0u8;4];
                        for (i,v) in corners.iter().enumerate() {
                            occ[i]=ao(w,p,ivec3(n[0],n[1],n[2]),*v);
                            let s=(0.70+0.30* *shade)*variance*[1.,0.86,0.66,0.44][occ[i] as usize];
                            let uv=Atlas::uv(block,f,i);
                            mesh.vertices.push(lit_vertex(x as f32+v[0],y as f32+v[1],z as f32+v[2],uv,Color::new(s,s,s,1.),*n,exposure));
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
        let dx=if lx<SKY_PAD {-1}else if lx>=CHUNK-SKY_PAD {1}else{0};
        let dz=if lz<SKY_PAD {-1}else if lz>=CHUNK-SKY_PAD {1}else{0};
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
    pub fn draw_water(&self,eye:Vec3,dir:Vec3,range:f32) {
        let mut chunks:Vec<_>=self.water.iter().filter(|(k,_)|potentially_visible(**k,eye,dir,range)).collect();
        let dist=|k:ChunkKey|{let x=(k.0*CHUNK+CHUNK/2) as f32-eye.x;let z=(k.1*CHUNK+CHUNK/2) as f32-eye.z;x*x+z*z};
        chunks.sort_unstable_by(|a,b|dist(*b.0).total_cmp(&dist(*a.0)));
        for (_,meshes) in chunks{for mesh in meshes{draw_mesh(mesh);}}
    }
    pub fn draw(&self,eye:Vec3,dir:Vec3,range:f32) {
        for (&k,chunk) in &self.chunks {if potentially_visible(k,eye,dir,range){for mesh in chunk {draw_mesh(mesh);}}}
    }
}

#[cfg(test)]
mod lod_tests{
    use super::*;
    #[test] fn roof_reduces_skylight_and_edits_restore_it(){
        let mut w=World::empty();w.blank_chunk((0,0));
        let p=ivec3(8,5,8);
        assert!(SkyColumns::new(&w,0,0).exposure(p)>0.9);
        for z in 7..=9{for x in 7..=9{w.set(ivec3(x,9,z),Block::Stone);}}
        assert!(SkyColumns::new(&w,0,0).exposure(p)<0.1);
        w.set(ivec3(8,9,8),Block::Air);
        assert!(SkyColumns::new(&w,0,0).exposure(p)>0.7);
        w.set(ivec3(8,9,8),Block::Leaves);
        let shade=SkyColumns::new(&w,0,0).exposure(p);
        assert!(shade>0.3&&shade<0.7);
    }
    #[test] fn radius_is_radial(){assert!(in_view_radius((20,0),(0,0),20));assert!(!in_view_radius((20,20),(0,0),20));assert!(in_view_radius((-20,0),(0,0),20));assert!(!in_view_radius((625000,625000),(0,0),20));}
    #[test] fn water_faces_respect_land_and_chunk_boundaries(){assert!(!water_face_visible(2,Block::Sand,true));assert!(!water_face_visible(0,Block::Water,true));assert!(!water_face_visible(0,Block::Air,false));assert!(!water_face_visible(3,Block::Air,true));assert!(water_face_visible(2,Block::Air,true));assert!(water_face_visible(0,Block::Air,true));}
    #[test] fn full_chunks_fit_near_region(){for x in -8..8{for z in -8..8{for dx in -5..=5{for dz in -5..=5{assert!(near_region(region_key((x+dx,z+dz)),(x,z)));}}}}}
    #[test] fn region_edges_match_near_samples(){
        let width=REGION*CHUNK;
        for z in (-width..width).step_by(4){for x in [-width,-4,0,width-4,width]{
            assert_eq!(cell_height(x,z,true,42),cell_height(x,z,false,42));
        }}
        assert_eq!(cell_step(16,16,true),8);
        assert_eq!(cell_step(16,16,false),4);
    }
    #[test] fn sample_is_deterministic(){assert_eq!(sample_height(-4,0,4,42),sample_height(-4,0,4,42));assert!(sample_height(0,0,4,42).0>SEA_LEVEL as f32);}
}
