use macroquad::prelude::*;
mod world;
mod mesh;
mod player;
mod visual;
use visual::{Atlas,Atmosphere};
use world::{World,Block,HOTBAR,raycast,chunk_key};
use mesh::ChunkMeshes;
use player::Player;

fn config()->Conf {
    Conf{window_title:"RustCraft | Voxel Sandbox".into(),window_width:1280,window_height:720,high_dpi:true,..Default::default()}
}

fn capture(active:bool) { set_cursor_grab(active); show_mouse(!active); }
fn key(k:KeyCode)->f32 { if is_key_down(k){1.}else{0.} }

#[macroquad::main(config)]
async fn main() {
    let mut world=World::generate(20261211);
    let mut meshes=ChunkMeshes::new(&world);
    let mut player=Player::new(&world);
    let mut selected=0usize;
    let mut atmosphere=Atmosphere::new();
    let mut active=false;
    let keys=[KeyCode::Key1,KeyCode::Key2,KeyCode::Key3,KeyCode::Key4,KeyCode::Key5,KeyCode::Key6,KeyCode::Key7,KeyCode::Key8];
    loop {
        let dt=get_frame_time().min(0.05);
        let mut just_captured=false;
        if is_key_pressed(KeyCode::Escape) && active { active=false; capture(false); }
        if !active && is_mouse_button_pressed(MouseButton::Left) {
            active=true; just_captured=true; capture(true);
        }
        if active && !just_captured {
            player.look(mouse_delta_position());
            atmosphere.advance(dt);
            if is_key_pressed(KeyCode::T) {atmosphere.time=(atmosphere.time+0.125).rem_euclid(1.);}
            if is_key_pressed(KeyCode::R) {
                world.ensure_near((0,0));player=Player::new(&world);
                let _=world.stream((0,0));meshes=ChunkMeshes::new(&world);
            }
            let input=vec2(key(KeyCode::D)-key(KeyCode::A),key(KeyCode::W)-key(KeyCode::S));
            player.update(&world,dt,input,is_key_pressed(KeyCode::Space),is_key_down(KeyCode::LeftShift),is_key_down(KeyCode::Space),is_key_down(KeyCode::LeftControl));
            for (i,k) in keys.iter().enumerate() { if is_key_pressed(*k) { selected=i; } }
            let wheel=mouse_wheel().1;
            if wheel!=0. { selected=(selected as i32-wheel.signum() as i32).rem_euclid(HOTBAR.len() as i32) as usize; }
            if let Some(hit)=raycast(&world,player.eye(),player.direction(),6.0) {
                if is_mouse_button_pressed(MouseButton::Left) && hit.block.y>0 {
                    if world.set(hit.block,Block::Air) { meshes.changed(&world,hit.block); }
                } else if is_mouse_button_pressed(MouseButton::Right) {
                    let p=hit.block+hit.normal;
                    if hit.normal!=IVec3::ZERO && World::inside(p) && !world.get(p).is_solid() && !player.intersects(p) {
                        if world.set(p,HOTBAR[selected]) { meshes.changed(&world,p); }
                    }
                }
            }
        }
        let center=chunk_key(player.feet.x.floor() as i32,player.feet.z.floor() as i32);
        let changes=world.stream(center);
        meshes.sync(&world,changes);
        let eye=player.eye();
        let underwater=world.submerged(eye);
        clear_background(atmosphere.backdrop(underwater));
        set_camera(&Camera3D{position:eye,target:eye+player.direction(),up:Vec3::Y,fovy:72.0_f32.to_radians(),z_far:180.,..Default::default()});
        if !underwater{atmosphere.celestial(eye);}
        atmosphere.begin(eye,underwater,false);
        meshes.draw();
        atmosphere.end();
        if let Some(hit)=raycast(&world,eye,player.direction(),6.) {
            draw_cube_wires(hit.block.as_vec3()+Vec3::splat(0.5),Vec3::splat(1.006),BLACK);
        }
        atmosphere.begin(eye,underwater,true);
        meshes.draw_water(eye);
        atmosphere.end();
        set_default_camera();
        if underwater{draw_rectangle(0.,0.,screen_width(),screen_height(),Color::new(0.02,0.22,0.34,0.11));}
        hud(&player,selected,active,world.count(),&meshes.atlas,&atmosphere,underwater);
        next_frame().await;
    }
}

fn hud(p:&Player,selected:usize,active:bool,chunks:usize,atlas:&Atlas,atmosphere:&Atmosphere,underwater:bool) {
    let w=screen_width(); let h=screen_height();
    let cx=w/2.; let cy=h/2.;
    draw_line(cx-7.,cy,cx+7.,cy,3.,BLACK); draw_line(cx,cy-7.,cx,cy+7.,3.,BLACK);
    draw_line(cx-6.,cy,cx+6.,cy,1.,WHITE); draw_line(cx,cy-6.,cx,cy+6.,1.,WHITE);
    draw_rectangle(12.,12.,330.,77.,Color::new(0.,0.,0.,0.57));
    draw_text("RUSTCRAFT  /  CREATIVE",22.,34.,21.,WHITE);
    draw_text(&format!("XYZ {:.1} {:.1} {:.1} | {} FPS",p.feet.x,p.feet.y,p.feet.z,get_fps()),22.,55.,17.,WHITE);
    draw_text(&format!("Chunks: {}  |  {}",chunks,atmosphere.label()),22.,76.,17.,WHITE);
    if underwater {draw_text("UNDERWATER | SPACE ascend / CTRL dive",18.,109.,19.,WHITE);}
    let slot=(w/10.).min(58.);
    let start=cx-slot*HOTBAR.len() as f32/2.;
    let y=h-slot-22.;
    for (i,b) in HOTBAR.iter().enumerate() {
        let x=start+i as f32*slot;
        draw_rectangle(x+1.,y,slot-2.,slot,Color::new(0.05,0.07,0.09,0.82));
        draw_rectangle_lines(x+1.,y,slot-2.,slot,if i==selected{3.}else{1.},if i==selected{WHITE}else{GRAY});
        atlas.icon(*b,x+slot*0.22,y+slot*0.23,slot*0.56);
        draw_text(&(i+1).to_string(),x+5.,y+14.,15.,WHITE);
    }
    let name=HOTBAR[selected].name();
    let size=measure_text(name,None,23,1.);
    draw_text(name,cx-size.width/2.,y-10.,23.,WHITE);
    if !active {
        draw_rectangle(0.,0.,w,h,Color::new(0.025,0.04,0.07,0.72));
        let title="RUSTCRAFT"; let a=measure_text(title,None,54,1.);
        draw_text(title,cx-a.width/2.,cy-40.,54.,WHITE);
        let lines=["Click to enter the world","WASD · Move    SPACE · Jump    SHIFT · Sprint","LMB · Break    RMB · Place    1–8 · Select","ESC · Pause    R · Respawn    T · Time"];
        for (i,line) in lines.iter().enumerate() {
            let size=measure_text(line,None,22,1.);
            draw_text(line,cx-size.width/2.,cy+8.+i as f32*30.,22.,WHITE);
        }
    }
}
