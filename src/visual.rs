use macroquad::prelude::*;
use macroquad::material::{load_material,gl_use_material,gl_use_default_material,Material,MaterialParams};
use macroquad::miniquad::{BlendState,Equation,BlendFactor,BlendValue,Comparison,PipelineParams,ShaderSource,UniformDesc,UniformType};
use crate::world::{Block,hash};

const TILE:u32=16;
const CELL:u32=18;
const COLS:u32=4;
const ROWS:u32=5;
const WIDTH:u32=COLS*CELL;
const HEIGHT:u32=ROWS*CELL;

pub fn tile(block:Block,face:usize)->u32 {
    match block {
        Block::Air|Block::Dirt=>0,
        Block::Grass if face==2=>1,
        Block::Grass if face==3=>0,
        Block::Grass=>2,
        Block::Stone=>3,
        Block::Log if face==2||face==3=>5,
        Block::Log=>4,
        Block::Leaves=>6,
        Block::Planks=>7,
        Block::Sand=>8,
        Block::Snow=>9,
        Block::Water=>10,
        Block::CraftingTable=>11,Block::CoalOre=>12,Block::IronOre=>13,Block::GoldOre=>14,Block::DiamondOre=>15,Block::Furnace=>16,
    }
}
fn pixel(id:u32,x:u32,y:u32)->[u8;4] {
    let n=hash(x as i32,y as i32,id.wrapping_mul(9173)+123);
    let grain=(n%23) as i32-11;
    let dirt=(126,88,57);
    let grass=(85,149,49);
    let (r,g,b)=match id {
        0=>dirt,
        1=>grass,
        2=>if y<3+(hash(x as i32,0,72)%3) {grass}else{dirt},
        3=>{if n%13==0 {(99,104,106)} else {(137,141,143)}},
        4=>{let k=(hash(x as i32,0,91)%38) as i32; if x%5==0{(72+k/2,48+k/3,30+k/4)}else{(105+k,69+k/2,40+k/3)}},
        5=>{let d=(x as i32-7).abs().max((y as i32-7).abs());if d%3==0 {(139,101,60)}else{(185,143,85)}},
        6=>{let cluster=hash((x/3) as i32,(y/3) as i32,601)%7; if n%9==0 {(31,74,32)}else if cluster<2 {(89,145,54)}else if cluster<4 {(49,104,40)}else{(65,126,46)}},
        7=>{if y%4==0 || (x+(y/4%2)*8)%16==0 {(111,75,43)}else{(185,141,85)}},
        8=>(218,202,153),
        9=>(232,241,246),
        10=>if (x+y/3)%9==0 {(72,153,199)}else{(40,110,169)},
        11=>if x%5==0||y%5==0 {(91,56,32)}else{(177,122,63)},
        12..=15=>if hash((x/3) as i32,(y/3) as i32,id)%4==0 {match id{12=>(41,43,45),13=>(197,149,122),14=>(230,190,63),_=>(75,218,211)}}else{(137,141,143)},
        16=>if x>3&&x<12&&y>6&&y<13 {(43,43,45)}else{(112,116,120)},
        _=>(255,0,255)
    };
    let variation=if id==9 {grain/3}else{grain};
    let c=|v:i32|(v+variation).clamp(0,255) as u8;
    [c(r),c(g),c(b),255]
}
pub struct Atlas {pub texture:Texture2D}
impl Atlas {
    pub fn new()->Self {
        let mut bytes=vec![0u8;(WIDTH*HEIGHT*4) as usize];
        for id in 0..COLS*ROWS {
            for y in 0..CELL {for x in 0..CELL {
                // Duplicate edge pixels into a one-pixel gutter to avoid atlas bleeding.
                let p=pixel(id,x.saturating_sub(1).min(TILE-1),y.saturating_sub(1).min(TILE-1));
                let tx=(id%COLS)*CELL+x;let ty=(id/COLS)*CELL+y;
                let i=((ty*WIDTH+tx)*4) as usize;
                bytes[i..i+4].copy_from_slice(&p);
            }}
        }
        let texture=Texture2D::from_rgba8(WIDTH as u16,HEIGHT as u16,&bytes);
        texture.set_filter(FilterMode::Nearest);
        Self{texture}
    }
    pub fn uv(block:Block,face:usize,corner:usize)->Vec2 {
        let id=tile(block,face);
        let x=(id%COLS)*CELL+1;let y=(id/COLS)*CELL+1;
        let (u,v)=[(0.,1.),(1.,1.),(1.,0.),(0.,0.)][corner];
        vec2((x as f32+0.5+u*15.)/WIDTH as f32,(y as f32+0.5+v*15.)/HEIGHT as f32)
    }
    pub fn icon(&self,block:Block,x:f32,y:f32,size:f32) {
        let id=tile(block,2);
        draw_texture_ex(&self.texture,x,y,WHITE,DrawTextureParams {
            source:Some(Rect::new(((id%COLS)*CELL+1) as f32,((id/COLS)*CELL+1) as f32,16.,16.)),
            dest_size:Some(vec2(size,size)),..Default::default()
        });
    }
}

const VERTEX:&str=r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Model;
uniform mat4 Projection;
varying mediump vec2 uv;
varying mediump vec4 color;
varying highp vec3 world_pos;
varying mediump vec4 face_light;
void main() {
    vec4 p=Model*vec4(position,1.0);
    gl_Position=Projection*p;
    world_pos=p.xyz;
    uv=texcoord;
    color=color0/255.0;
    face_light=normal;
}
"#;
const FRAGMENT:&str=r#"#version 100
precision mediump float;
varying mediump vec2 uv;
varying mediump vec4 color;
varying highp vec3 world_pos;
varying mediump vec4 face_light;
uniform sampler2D Texture;
uniform highp vec3 Eye;
uniform vec3 FogColor;
uniform vec3 AmbientColor;
uniform vec3 SunColor;
uniform vec3 SunDirection;
uniform vec2 FogRange;
uniform float WaterPass;
uniform float Clock;
uniform float Enhanced;
uniform float AOEnabled;
uniform float WaterFX;
// Atlas cells have one-pixel gutters. Sample continuous world coordinates
// rather than stretching a new tile over every triangle.
vec3 terrain_tile(float id,highp vec2 p){
    vec2 cell=vec2(mod(id,4.0),floor(id/4.0))*18.0;
    vec2 coord=(cell+vec2(1.5)+fract(p)*15.0)/vec2(72.0,90.0);
    return texture2D(Texture,coord).rgb;
}
vec3 projected_tile(float id,vec3 n){
    vec3 w=abs(n);w=w*w;w=w/max(w.x+w.y+w.z,0.001);
    highp vec3 p=world_pos*0.78;
    vec3 c=vec3(0.0);
    if(w.x>0.015)c+=terrain_tile(id,p.zy)*w.x;
    if(w.y>0.015)c+=terrain_tile(id,p.xz)*w.y;
    if(w.z>0.015)c+=terrain_tile(id,p.xy)*w.z;
    return c;
}
vec3 smooth_surface(vec3 n,highp float dist){
    if(uv.x< -2.5){
        if(dist>200.0)return vec3(0.54,0.55,0.56);
        return projected_tile(-uv.x-2.0,n);
    }
    vec4 w=max(color,vec4(0.0));float snow=max(uv.y,0.0);
    float total=max(dot(w,vec4(1.0))+snow,0.001);
    w/=total;snow/=total;
    // Exposed slopes lose grass cover naturally.
    float grass_slope=1.0-smoothstep(0.38,0.83,n.y);
    w.y+=w.x*grass_slope;w.x*=1.0-grass_slope;
    vec3 average=w.x*vec3(0.333,0.584,0.192)+w.y*vec3(0.494,0.345,0.224)
        +w.z*vec3(0.537,0.553,0.561)+w.w*vec3(0.855,0.792,0.600)+snow*vec3(0.910,0.945,0.965);
    if(dist>=180.0)return average;
    vec3 detail=vec3(0.0);
    if(w.x>0.002)detail+=w.x*projected_tile(1.0,n);
    if(w.y>0.002)detail+=w.y*projected_tile(0.0,n);
    if(w.z>0.002)detail+=w.z*projected_tile(3.0,n);
    if(w.w>0.002)detail+=w.w*projected_tile(8.0,n);
    if(snow>0.002)detail+=snow*projected_tile(9.0,n);
    return mix(detail,average,smoothstep(70.0,180.0,dist));
}
void main() {
    vec3 n=normalize(face_light.xyz+vec3(0.00001));
    float sky=clamp(face_light.w,0.035,1.0);
    highp float d=length((world_pos-Eye)/128.0)*128.0;
    bool smooth_mesh=uv.x< -0.5;
    vec3 tex=smooth_mesh?smooth_surface(n,d):texture2D(Texture,uv).rgb;
    float diffuse=max(dot(n,SunDirection),0.0);
    float hemi=0.64+0.36*max(n.y,0.0);
    // Keep a minimum cool cave ambient, but strongly attenuate direct light under roofs.
    vec3 light=vec3(0.018,0.024,0.037)+AmbientColor*hemi*sky+SunColor*diffuse*sky*sky;
    // Approximate linear lighting, then encode to display gamma.
    vec3 c=sqrt(max(tex*tex*light,vec3(0.0)));
    if(Enhanced<0.5){c=tex*sqrt(max(AmbientColor+SunColor*0.60,vec3(0.04)))*(0.72+0.28*max(n.y,0.0));}
    if(!smooth_mesh)c*=mix(vec3(1.0),color.rgb,AOEnabled);
    float alpha=1.0;
    if(WaterPass>0.5){
        alpha=color.a;
        if(WaterFX>0.5){
        highp vec3 view_dir=normalize(Eye-world_pos+vec3(0.00001));
        highp float wave=sin(world_pos.x*1.35+world_pos.z*0.75+Clock*1.3);
        vec3 ripple=normalize(n+vec3(wave*0.08,0.0,sin(world_pos.z*1.7-Clock)*0.08));
        float fresnel=pow(1.0-clamp(abs(dot(n,view_dir)),0.0,1.0),4.0);
        vec3 half_dir=normalize(SunDirection+view_dir+vec3(0.00001));
        float spec=pow(max(dot(ripple,half_dir),0.0),48.0)*sky;
        c=mix(c,FogColor,0.32*fresnel)+SunColor*spec*0.25;
        alpha=clamp(color.a+0.18*fresnel,0.0,1.0);
        }
    }
    float fog=smoothstep(FogRange.x,FogRange.y,d);
    gl_FragColor=vec4(mix(clamp(c,0.0,1.0),FogColor,fog),alpha);
}
"#;
fn terrain_material(water:bool)->Option<Material> {
    load_material(ShaderSource::Glsl{vertex:VERTEX,fragment:FRAGMENT},MaterialParams{
        pipeline_params:PipelineParams{
            depth_write:true,depth_test:if water{Comparison::Less}else{Comparison::LessOrEqual},
            color_blend:if water {Some(BlendState::new(Equation::Add,BlendFactor::Value(BlendValue::SourceAlpha),BlendFactor::OneMinusValue(BlendValue::SourceAlpha)))}else{None},
            ..Default::default()
        },
        uniforms:vec![UniformDesc::new("Eye",UniformType::Float3),UniformDesc::new("FogColor",UniformType::Float3),UniformDesc::new("AmbientColor",UniformType::Float3),UniformDesc::new("SunColor",UniformType::Float3),UniformDesc::new("SunDirection",UniformType::Float3),UniformDesc::new("FogRange",UniformType::Float2),UniformDesc::new("WaterPass",UniformType::Float1),UniformDesc::new("Clock",UniformType::Float1),UniformDesc::new("Enhanced",UniformType::Float1),UniformDesc::new("AOEnabled",UniformType::Float1),UniformDesc::new("WaterFX",UniformType::Float1)],
        ..Default::default()
    }).map_err(|e|eprintln!("Terrain shader unavailable: {:?}",e)).ok()
}
// Draw the sky first, from inside a camera-centered cube. Its shader never
// writes depth, so the entire voxel world can occlude clouds and celestial bodies.
const SKY_VERTEX:&str=r#"#version 100
attribute vec3 position;
uniform mat4 Model;
uniform mat4 Projection;
uniform highp vec3 Eye;
varying highp vec3 ray;
void main(){
    vec4 p=Model*vec4(position,1.0);
    ray=p.xyz-Eye;
    gl_Position=Projection*p;
}
"#;
const SKY_FRAGMENT:&str=r#"#version 100
precision highp float;
varying highp vec3 ray;
uniform vec3 Eye;
uniform vec3 HorizonColor;
uniform vec3 ZenithColor;
uniform vec3 SunDirection;
uniform float Day;
uniform float Twilight;
uniform float CloudClock;
uniform float CloudQuality;
float rand2(vec2 p){
    vec3 q=fract(vec3(p.xyx)*0.1031);
    q+=dot(q,q.yzx+33.33);
    return fract((q.x+q.y)*q.z);
}
float noise2(vec2 p){
    vec2 i=floor(p);vec2 f=fract(p);f=f*f*(3.0-2.0*f);
    return mix(mix(rand2(i),rand2(i+vec2(1.0,0.0)),f.x),
               mix(rand2(i+vec2(0.0,1.0)),rand2(i+vec2(1.0,1.0)),f.x),f.y);
}
float cloud_field(vec2 p){
    // Quantized cells create blocky cloud outlines instead of blurry white noise.
    vec2 q=floor(p/6.0)*6.0+3.0;
    return noise2(q/145.0)*0.72+noise2(q/43.0)*0.28;
}
void main(){
    vec3 d=normalize(ray);
    float elevation=max(d.y,0.0);
    vec3 col=mix(HorizonColor,ZenithColor,pow(elevation,0.55));
    float sun_dot=clamp(dot(d,SunDirection),-1.0,1.0);
    float sun_visible=smoothstep(-0.055,0.065,SunDirection.y);
    float warm=1.0-smoothstep(0.03,0.65,SunDirection.y);
    vec3 solar=mix(vec3(1.0,0.93,0.70),vec3(1.0,0.47,0.15),warm);
    float horizon_band=exp(-elevation*6.0);
    col+=solar*pow(max(sun_dot,0.0),9.0)*horizon_band*Twilight*0.22;
    // Broad atmospheric glow plus a smaller soft halo and a sharp solar disc.
    float halo=pow(max(sun_dot,0.0),95.0)*0.16;
    float glow=pow(max(sun_dot,0.0),1200.0)*0.30;
    float disc=smoothstep(0.9990,0.99965,sun_dot);
    col+=solar*(halo+glow)*sun_visible;
    col=mix(col,solar*1.14,disc*sun_visible);
    // Stable star directions, fading in as the sky darkens.
    vec2 st=vec2(atan(d.z,d.x)/6.2831853+0.5,asin(clamp(d.y,-1.0,1.0))/3.1415926+0.5)*vec2(520.0,260.0);
    vec2 si=floor(st);
    float h=rand2(si);
    vec2 center=vec2(rand2(si+17.1),rand2(si+59.2))*0.55+0.225;
    float star=(1.0-smoothstep(0.035,0.13,length(fract(st)-center)))*step(0.984,h);
    col+=vec3(0.78,0.86,1.0)*star*(1.0-Day)*(1.0-Day)*smoothstep(0.01,0.25,elevation)*(0.65+0.35*sin(CloudClock*0.65+h*55.0));
    vec3 moon_dir=-SunDirection;
    float moon_dot=dot(d,moon_dir);
    float moon_visibility=smoothstep(-0.05,0.08,moon_dir.y);
    float moon_disc=smoothstep(0.99935,0.99975,moon_dot);
    vec3 moon=vec3(0.79,0.86,0.98);
    col+=moon*pow(max(moon_dot,0.0),350.0)*0.11*moon_visibility;
    col=mix(col,moon,moon_disc*moon_visibility);
    // Three horizontal slices form a cheap stylized cloud slab, with darker
    // undersides and warmer sun-facing edges. These are sky visuals, not blocks.
    if(CloudQuality>0.5 && d.y>0.018 && Eye.y<112.0){
        float near_t=(112.0-Eye.y)/d.y;
        float fade=1.0-smoothstep(1000.0,2400.0,near_t);
        if(fade>0.001){
            vec2 wind=vec2(CloudClock*0.85,CloudClock*0.28);
            vec2 base=Eye.xz+d.xz*near_t-wind;
            float lower=cloud_field(base);
            float middle=0.0;
            float upper=0.0;
            if(CloudQuality>1.5){middle=cloud_field(base+d.xz*(4.0/d.y));upper=cloud_field(base+d.xz*(8.0/d.y));}
            float a0=smoothstep(0.54,0.57,lower);
            float a1=smoothstep(0.57,0.60,middle);
            float a2=smoothstep(0.60,0.63,upper);
            float coverage=max(a0,max(a1,a2));
            float edge=clamp((lower-cloud_field(base+SunDirection.xz*12.0))*3.5+0.5,0.0,1.0);
            vec3 cloud_night=vec3(0.095,0.12,0.21);
            vec3 cloud_day=mix(vec3(0.68,0.75,0.83),vec3(0.98,0.98,0.94),edge);
            vec3 cloud=mix(cloud_night,cloud_day,Day);
            cloud=mix(cloud,vec3(0.98,0.58,0.35),Twilight*(0.35+edge*0.40));
            cloud*=0.86+0.14*max(a1,a2);
            col=mix(col,cloud,coverage*fade*0.96);
        }
    }
    gl_FragColor=vec4(clamp(col,0.0,1.0),1.0);
}
"#;
fn sky_material()->Option<Material>{
    load_material(ShaderSource::Glsl{vertex:SKY_VERTEX,fragment:SKY_FRAGMENT},MaterialParams{
        pipeline_params:PipelineParams{depth_write:false,depth_test:Comparison::Always,..Default::default()},
        uniforms:vec![
            UniformDesc::new("Eye",UniformType::Float3),
            UniformDesc::new("HorizonColor",UniformType::Float3),
            UniformDesc::new("ZenithColor",UniformType::Float3),
            UniformDesc::new("SunDirection",UniformType::Float3),
            UniformDesc::new("Day",UniformType::Float1),
            UniformDesc::new("Twilight",UniformType::Float1),
            UniformDesc::new("CloudClock",UniformType::Float1),UniformDesc::new("CloudQuality",UniformType::Float1)
        ],
        ..Default::default()
    }).map_err(|e|eprintln!("Sky shader unavailable: {:?}",e)).ok()
}
pub struct Atmosphere { material:Option<Material>, water:Option<Material>, sky_material:Option<Material>, cloud_clock:f32, pub time:f32 }
impl Atmosphere {
    pub fn new()->Self {Self{material:terrain_material(false),water:terrain_material(true),sky_material:sky_material(),cloud_clock:0.,time:0.27}}
    pub fn advance(&mut self,dt:f32){self.time=(self.time+dt/720.).rem_euclid(1.);self.cloud_clock+=dt;}
    pub fn angle(&self)->f32{(self.time-0.25)*std::f32::consts::TAU}
    pub fn sun_direction(&self)->Vec3 {
        let a=self.angle();vec3(a.sin(),a.cos(),-0.30).normalize()
    }
    pub fn daylight(&self)->f32 {
        ((self.angle().cos()+0.10)/0.45).clamp(0.,1.)
    }
    fn twilight(&self)->f32{(1.-self.sun_direction().y.abs()*3.5).clamp(0.,1.)}
    fn sky_palette(&self)->(Vec3,Vec3){
        let day=self.daylight();let twilight=self.twilight();
        let horizon=vec3(0.035,0.049,0.105).lerp(vec3(0.68,0.81,0.92),day)
            .lerp(vec3(0.84,0.39,0.20),twilight*0.68);
        let zenith=vec3(0.008,0.016,0.048).lerp(vec3(0.18,0.47,0.81),day)
            .lerp(vec3(0.20,0.16,0.32),twilight*0.5);
        (horizon,zenith)
    }
    pub fn sky(&self)->Color {
        let (horizon,_)=self.sky_palette();
        Color::new(horizon.x,horizon.y,horizon.z,1.)
    }
    pub fn label(&self)->String {
        let minutes=((self.time*1440.+360.) as u32)%1440;
        format!("{:02}:{:02}",minutes/60,minutes%60)
    }
    pub fn backdrop(&self,underwater:bool)->Color {
        if underwater {let d=self.daylight();Color::new(0.025+0.055*d,0.11+0.18*d,0.18+0.24*d,1.)}else{self.sky()}
    }
    pub fn begin(&self,eye:Vec3,underwater:bool,water_pass:bool,range:f32,graphics:&crate::graphics::Graphics) {
        let material=if water_pass{&self.water}else{&self.material};
        if let Some(m)=material {
            let sky=self.backdrop(underwater);let day=self.daylight();
            m.set_uniform("Eye",eye);
            m.set_uniform("FogColor",vec3(sky.r,sky.g,sky.b));
            let direction=self.sun_direction();
            let warm=(1.-direction.y.abs()*2.5).clamp(0.,1.);
            let sunlight=vec3(0.88,0.81,0.70).lerp(vec3(1.0,0.39,0.13),warm)*((direction.y+0.04)*4.).clamp(0.,1.);
            let moonlight=vec3(0.035,0.065,0.13)*(-direction.y*3.).clamp(0.,1.);
            let ambient=vec3(0.045,0.07,0.14).lerp(vec3(0.33,0.42,0.52),day);
            let tint=if underwater{vec3(0.34,0.66,0.82)}else{Vec3::ONE};
            m.set_uniform("AmbientColor",ambient*tint);
            m.set_uniform("SunColor",(sunlight+moonlight)*tint);
            m.set_uniform("SunDirection",if direction.y>=0.{direction}else{-direction});
            m.set_uniform("FogRange",if underwater{vec2(2.,17.)}else{vec2(range*if graphics.extended_fog{0.78}else{0.48},range)});
            m.set_uniform("WaterPass",if water_pass{1.0f32}else{0.0f32});
            m.set_uniform("Clock",get_time() as f32%10000.);
            m.set_uniform("Enhanced",if graphics.shading==crate::graphics::Shading::Enhanced{1.0f32}else{0.0f32});
            m.set_uniform("AOEnabled",if graphics.ambient_occlusion{1.0f32}else{0.0f32});
            m.set_uniform("WaterFX",if graphics.water_effects{1.0f32}else{0.0f32});
            gl_use_material(m);
        }
    }
    pub fn end(&self){gl_use_default_material();}
    pub fn celestial(&self,eye:Vec3,range:f32,graphics:&crate::graphics::Graphics) {
        if let Some(m)=self.sky_material.as_ref().filter(|_|graphics.atmospheric_sky){
            let (horizon,zenith)=self.sky_palette();
            m.set_uniform("Eye",eye);
            m.set_uniform("HorizonColor",horizon);
            m.set_uniform("ZenithColor",zenith);
            m.set_uniform("SunDirection",self.sun_direction());
            m.set_uniform("Day",self.daylight());
            m.set_uniform("Twilight",self.twilight());
            m.set_uniform("CloudClock",self.cloud_clock);
            m.set_uniform("CloudQuality",graphics.clouds.level());
            gl_use_material(m);
            // All cube faces fit well inside the far clip; opaque terrain is
            // rendered afterwards with its own depth-writing material.
            draw_cube(eye,Vec3::splat(range*2.0),None,WHITE);
            gl_use_default_material();
            return;
        }
        // Older drivers retain a simple sun, moon and star fallback.
        let distance=range*1.5;let scale=distance/110.;
        let dir=self.sun_direction();
        if dir.y>0. {draw_cube(eye+dir*distance,Vec3::splat(7.*scale),None,Color::new(1.,0.92,0.65,1.));}
        else {draw_cube(eye-dir*distance,Vec3::splat(5.*scale),None,Color::new(0.76,0.84,0.97,1.));}
        if self.daylight()<0.4 {
            for i in 0..140 {
                let az=hash(i,17,19) as f32/u32::MAX as f32*std::f32::consts::TAU;
                let y=0.05+0.95*hash(i,21,20) as f32/u32::MAX as f32;
                let r=(1.-y*y).sqrt();
                let p=eye+vec3(az.cos()*r,y,az.sin()*r)*distance*1.15;
                let v=0.65+0.3*(hash(i,9,23)%10) as f32/10.;
                draw_cube(p,Vec3::splat(0.30*scale),None,Color::new(v,v,v,1.));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn atlas_coordinates_stay_in_bounds(){
        for b in crate::world::HOTBAR {for face in 0..6 {for corner in 0..4 {
            let p=Atlas::uv(b,face,corner);
            assert!(p.x>0.&&p.x<1.&&p.y>0.&&p.y<1.);
        }}}
    }
    #[test] fn grass_uses_distinct_faces(){
        assert_ne!(tile(Block::Grass,0),tile(Block::Grass,2));
        assert_eq!(tile(Block::Grass,3),tile(Block::Dirt,2));
    }
}
