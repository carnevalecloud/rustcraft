// A continuous, piecewise-linear density field sampled at voxel centers.
// Six tetrahedra share the same diagonal convention in every cell. The field
// evaluation, ray picking and triangulation use exactly the same decomposition.
use macroquad::prelude::*;
use crate::world::{Block,World,Hit,chunk_key,HEIGHT};

pub const CORNERS:[[i32;3];8]=[[0,0,0],[1,0,0],[0,1,0],[1,1,0],[0,0,1],[1,0,1],[0,1,1],[1,1,1]];
pub const TETS:[[usize;4];6]=[[0,1,3,7],[0,1,5,7],[0,2,3,7],[0,2,6,7],[0,4,5,7],[0,4,6,7]];
pub fn offset(i:usize)->IVec3{let c=CORNERS[i];ivec3(c[0],c[1],c[2])}
pub fn natural(b:Block)->bool{matches!(b,Block::Grass|Block::Dirt|Block::Stone|Block::Sand|Block::Snow|Block::CoalOre|Block::IronOre|Block::GoldOre|Block::DiamondOre)}
pub fn density(w:&World,p:IVec3)->f32{
    if p.y<0{return 1.;}
    density_of(w,p,w.get(p))
}
fn density_of(w:&World,p:IVec3,block:Block)->f32{
    if p.y<0{return 1.;}
    let inside=natural(block);
    if let Some(v)=w.surface_sample(p){
        // Preserve the sign of edited voxels; only the original surface pair
        // receives fractional density. Interior caves use occupancy samples.
        if inside&&v>=0.{return v.max(0.04);}
        if !inside&&v<0.&&!block.is_solid(){return v.min(-0.04);}
    }
    if inside{1.}else{-1.}
}
pub fn gradient(w:&World,p:IVec3)->Vec3{
    vec3(density(w,p-IVec3::X)-density(w,p+IVec3::X),density(w,p-IVec3::Y)-density(w,p+IVec3::Y),density(w,p-IVec3::Z)-density(w,p+IVec3::Z))
}
fn simplex(p:Vec3)->(IVec3,[usize;4],[f32;4]){
    let q=p-Vec3::splat(0.5);
    let base=q.floor().as_ivec3();
    let f=q-base.as_vec3();
    let mut a=[0usize,1,2];
    a.sort_unstable_by(|&i,&j|f[j].total_cmp(&f[i]).then_with(||i.cmp(&j)));
    let ids=[0,1<<a[0],(1<<a[0])|(1<<a[1]),7];
    let weights=[1.-f[a[0]],f[a[0]]-f[a[1]],f[a[1]]-f[a[2]],f[a[2]]];
    (base,ids,weights)
}
pub fn sample(w:&World,p:Vec3)->f32{
    let (base,ids,weights)=simplex(p);
    let mut value=0.;
    for i in 0..4{value+=weights[i]*density(w,base+offset(ids[i]));}
    value
}
pub fn solid_at(w:&World,p:Vec3)->bool{
    let b=p.floor().as_ivec3();
    if b.y<0||!w.loaded(chunk_key(b.x,b.z)){return true;}
    let block=w.get(b);
    (block.is_solid()&&!natural(block))||sample(w,p)>0.0001
}
pub fn target(w:&World,p:Vec3)->Option<IVec3>{
    let (base,ids,weights)=simplex(p);
    let mut best=None;let mut weight=-1.;
    for i in 0..4{
        let q=base+offset(ids[i]);
        if natural(w.get(q))&&weights[i]>weight{best=Some(q);weight=weights[i];}
    }
    best
}
pub fn pick(w:&World,origin:Vec3,direction:Vec3,reach:f32)->Option<Hit>{
    if direction.length_squared()<1e-10{return None;}
    let d=direction.normalize();
    let count=(reach/0.035).ceil() as usize;
    let mut previous=origin;
    for i in 0..=count{
        let p=origin+d*(i as f32*0.035).min(reach);
        let b=p.floor().as_ivec3();
        if !w.loaded(chunk_key(b.x,b.z)){return None;}
        let block=w.get(b);
        let natural_hit=sample(w,p)>0.;
        if (block.is_solid()&&!natural(block))||natural_hit{
            let mut lo=previous;let mut hi=p;
            for _ in 0..7{let mid=(lo+hi)*0.5;if solid_at(w,mid){hi=mid}else{lo=mid}}
            let c=hi.floor().as_ivec3();
            let q=if w.get(c).is_solid()&&!natural(w.get(c)){c}else{target(w,hi)?};
            // Choose an empty cardinal neighbor nearest the ray entry, for placement.
            let mut normal=IVec3::ZERO;let mut best=f32::INFINITY;
            for n in [IVec3::X,-IVec3::X,IVec3::Y,-IVec3::Y,IVec3::Z,-IVec3::Z]{
                let r=q+n;
                if World::inside(r)&&!w.get(r).is_solid(){
                    let center=r.as_vec3()+Vec3::splat(0.5);
                    let score=center.distance_squared(lo)+0.15*d.dot(n.as_vec3());
                    if score<best{best=score;normal=n;}
                }
            }
            return Some(Hit{block:q,normal});
        }
        previous=p;
    }
    None
}
// Blend neighboring natural samples continuously, rather than selecting a
// different material for each triangle. Ore is still identified separately.
pub fn material_index(b:Block)->usize{
    match b{Block::Grass=>0,Block::Dirt=>1,Block::Sand=>3,Block::Snow=>4,_=>2}
}
pub fn material_weights(w:&World,p:Vec3,fallback:Block)->[f32;5]{
    let q=p-Vec3::splat(0.5);let base=q.floor().as_ivec3();let r=q-base.as_vec3();
    let mut weights=[0.;5];let mut total=0.;
    for i in 0..8{
        let d=offset(i);let b=w.get(base+d);
        if !natural(b){continue;}
        let factor=|v:f32,n:i32|if n==0{1.-v}else{v};
        let weight=factor(r.x,d.x)*factor(r.y,d.y)*factor(r.z,d.z);
        weights[material_index(b)]+=weight;total+=weight;
    }
    if total>0.0001{for v in &mut weights{*v/=total;}}else{weights[material_index(fallback)]=1.;}
    weights
}
pub fn excavation(w:&World,center:IVec3,radius:i32)->Vec<IVec3>{
    let mut blocks=Vec::new();
    for z in -radius..=radius{for y in -radius..=radius{for x in -radius..=radius{
        if x*x+y*y+z*z>radius*radius{continue;}
        let p=center+ivec3(x,y,z);
        if p.y>0&&World::inside(p)&&w.loaded(chunk_key(p.x,p.z))&&natural(w.get(p)){blocks.push(p);}
    }}}
    blocks
}
#[derive(Clone,Copy)]
pub struct SurfaceVertex{pub pos:Vec3,pub normal:Vec3}
pub struct Triangle{pub vertices:[SurfaceVertex;3],pub material:Block}
// Fractional surface densities create slopes; occupancy samples retain all
// air pockets, including caves and player-dug tunnels, rather than a heightmap.
pub fn polygonize(w:&World,base:IVec3,blocks:[Block;8],mut emit:impl FnMut(Triangle)){
    let mut values=[-1.;8];let mut positive=0;
    for i in 0..8{
        values[i]=density_of(w,base+offset(i),blocks[i]);if values[i]>0.{positive+=1;}
    }
    if positive==0||positive==8{return;}
    let mut gradients=[Vec3::ZERO;8];
    for i in 0..8{gradients[i]=gradient(w,base+offset(i));}
    let position=|i:usize|(base+offset(i)).as_vec3()+Vec3::splat(0.5);
    let edge=|a:usize,b:usize|{
        let t=values[a]/(values[a]-values[b]);
        let normal=gradients[a].lerp(gradients[b],t).normalize_or_zero();
        SurfaceVertex{pos:position(a).lerp(position(b),t),normal}
    };
    for tet in TETS{
        let mut inside=[0usize;4];let mut outside=[0usize;4];let mut ni=0;let mut no=0;
        for i in tet{if values[i]>0.{inside[ni]=i;ni+=1;}else{outside[no]=i;no+=1;}}
        if ni==0||no==0{continue;}
        let inward=inside[..ni].iter().map(|&i|position(i)).sum::<Vec3>()/ni as f32;
        let outward=outside[..no].iter().map(|&i|position(i)).sum::<Vec3>()/no as f32;
        let material=inside[..ni].iter().map(|&i|blocks[i]).find(|&b|natural(b)).unwrap_or(Block::Stone);
        let mut tri=|mut vertices:[SurfaceVertex;3]|{
            let mut n=(vertices[1].pos-vertices[0].pos).cross(vertices[2].pos-vertices[0].pos);
            if n.dot(outward-inward)<0.{vertices.swap(1,2);n=-n;}
            let n=n.normalize_or_zero();
            for v in &mut vertices{if v.normal.length_squared()<0.01||v.normal.dot(n)<0.05{v.normal=n;}}
            if n.length_squared()>0.1{emit(Triangle{vertices,material});}
        };
        if ni==1{tri([edge(inside[0],outside[0]),edge(inside[0],outside[1]),edge(inside[0],outside[2])]);}
        else if no==1{tri([edge(inside[0],outside[0]),edge(inside[1],outside[0]),edge(inside[2],outside[0])]);}
        else{
            let a=edge(inside[0],outside[0]);let b=edge(inside[0],outside[1]);let c=edge(inside[1],outside[0]);let d=edge(inside[1],outside[1]);
            tri([a,b,c]);tri([b,d,c]);
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn material_weights_and_brush(){
        let mut w=World::empty();w.blank_chunk((0,0));
        w.set(ivec3(4,4,4),Block::Grass);w.set(ivec3(5,4,4),Block::Dirt);
        w.set(ivec3(4,5,4),Block::Planks);w.set(ivec3(4,0,4),Block::Stone);
        let weights=material_weights(&w,vec3(5.,4.5,4.5),Block::Stone);
        assert!((weights[0]-0.5).abs()<0.001&&(weights[1]-0.5).abs()<0.001);
        let blocks=excavation(&w,ivec3(4,4,4),2);
        assert_eq!(blocks.len(),2);assert!(!blocks.contains(&ivec3(4,5,4)));
        assert!(excavation(&w,ivec3(4,1,4),2).is_empty());
    }
    #[test] fn field_and_mesh_agree(){
        let mut w=World::empty();w.blank_chunk((0,0));let p=ivec3(4,4,4);w.set(p,Block::Stone);
        assert!(sample(&w,p.as_vec3()+Vec3::splat(0.5))>0.);
        assert!(sample(&w,p.as_vec3()+vec3(1.,0.5,0.5)).abs()<0.001);
        let mut triangles=0;
        polygonize(&w,p,std::array::from_fn(|i|w.get(p+offset(i))),|t|{
            for v in t.vertices{assert!(sample(&w,v.pos).abs()<0.001);}
            triangles+=1;
        });
        assert!(triangles>0);
        w.set(p,Block::Air);assert!(sample(&w,p.as_vec3()+Vec3::splat(0.5))<0.);
    }
    #[test] fn ray_picks_terrain_and_buildings(){
        let mut w=World::empty();w.blank_chunk((0,0));let p=ivec3(4,4,4);
        w.set(p,Block::Stone);let hit=pick(&w,vec3(4.5,7.,4.5),-Vec3::Y,5.).unwrap();assert_eq!(hit.block,p);assert_eq!(hit.normal,IVec3::Y);
        w.set(p,Block::Planks);assert_eq!(pick(&w,vec3(4.5,7.,4.5),-Vec3::Y,5.).unwrap().block,p);
    }
}
