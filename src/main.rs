use macroquad::prelude::*;
mod world;
mod mesh;
mod player;
mod visual;
mod save;
mod menu;
mod inventory;
mod survival;
mod graphics;
mod terrain;
use graphics::Graphics;
use inventory::{Session,Item};
use std::path::PathBuf;
use visual::{Atlas,Atmosphere};
use world::{World,Block,HOTBAR,raycast,chunk_key};
use mesh::{ChunkMeshes,Horizon};
use player::Player;

fn aa_samples()->i32 {Graphics::load().startup_msaa()}
fn config()->Conf {
    Conf{sample_count:aa_samples(),window_title:"RustCraft | Voxel Sandbox".into(),window_width:1280,window_height:720,high_dpi:true,..Default::default()}
}

fn capture(active:bool) { set_cursor_grab(active); show_mouse(!active); }
fn key(k:KeyCode)->f32 { if is_key_down(k){1.}else{0.} }

#[macroquad::main(config)]
async fn main() {
    capture(false);
    let mut menu=menu::Menu::new();
    let mut fov=72.0f32;let mut sensitivity=1.0f32;
    let mut graphics=Graphics::load();let startup_msaa=graphics.startup_msaa();let mut graphics_open=false;let mut graphics_message=String::new();
    loop{
        set_default_camera();
        if graphics_open{
            clear_background(Color::from_rgba(22,34,40,255));
            if menu::graphics_panel(&mut graphics,startup_msaa,&mut graphics_message){graphics_open=false;}
            next_frame().await;continue;
        }
        match menu.draw(){
            Some(menu::Action::Graphics)=>{graphics_open=true;graphics_message.clear();}
            Some(menu::Action::Quit)=>break,
            Some(menu::Action::Create(name,seed,mode,smooth))=>{
                match save::new_path(){
                    Ok(path)=>{
                        let w=World::generate_style(seed,smooth);let p=Player::new(&w);
                        let session=Session::new(mode);
                        let data=save::Save::capture(&name,&w,&p,0.27,0,&session);
                        match save::write(&path,&data){
                            Ok(())=>{next_frame().await;play(path,name,w,p,0.27,0,session,&mut fov,&mut sensitivity,&mut graphics,startup_msaa).await;menu.refresh();}
                            Err(e)=>menu.message=e.to_string(),
                        }
                    }
                    Err(e)=>menu.message=e.to_string(),
                }
            }
            Some(menu::Action::Load(path))=>{
                match save::read(&path){
                    Ok(s)=>{let (w,p)=s.restore();next_frame().await;play(path,s.name,w,p,s.time.rem_euclid(1.),s.selected,s.session,&mut fov,&mut sensitivity,&mut graphics,startup_msaa).await;menu.refresh();}
                    Err(e)=>menu.message=e.to_string(),
                }
            }
            None=>{}
        }
        next_frame().await;
    }
}
async fn play(path:PathBuf,name:String,mut world:World,mut player:Player,time:f32,mut selected:usize,mut session:Session,fov:&mut f32,sensitivity:&mut f32,graphics:&mut Graphics,startup_msaa:i32){
    let mut meshes=ChunkMeshes::new(&world);
    let mut horizon=Horizon::new();
    let mut atmosphere=Atmosphere::new();
    atmosphere.time=time;
    let mut active=session.creative()||!session.vitals.dead();
    capture(active);
    let mut mobs=survival::Mobs::new();
    let mut skip_input=true;
    let mut last_save=get_time();
    let mut message=String::new();
    let mut graphics_open=false;let mut graphics_message=String::new();
    let mut inventory_open=false;let mut swap=None;let mut recipe_page=0;
    let mut mining:Option<(IVec3,Option<Item>,f32)>=None;
    let mut brush=0i32;
    let keys=[KeyCode::Key1,KeyCode::Key2,KeyCode::Key3,KeyCode::Key4,KeyCode::Key5,KeyCode::Key6,KeyCode::Key7,KeyCode::Key8];
    loop {
        let dt=get_frame_time().min(0.05);
        if !session.creative()&&session.vitals.dead(){active=false;capture(false);}
        else if graphics_open { /* graphics panel owns Escape */ }
        else if inventory_open && (is_key_pressed(KeyCode::Escape)||is_key_pressed(KeyCode::E)) {
            inventory_open=false;active=true;capture(true);skip_input=true;swap=None;
        } else if active && !session.creative() && is_key_pressed(KeyCode::E){
            inventory_open=true;active=false;capture(false);mining=None;
        } else if is_key_pressed(KeyCode::Escape) {
            active=!active;capture(active);skip_input=true;
            if !active {
                message=match save::write(&path,&save::Save::capture(&name,&world,&player,atmosphere.time,selected,&session)){
                    Ok(())=>{last_save=get_time();"World saved.".into()},
                    Err(e)=>format!("Save failed: {}",e)
                };
            }
        }
        if active && !skip_input {
            player.look(mouse_delta_position()* *sensitivity);
            if world.smooth()&&session.creative()&&is_key_pressed(KeyCode::G){brush=(brush+1)%4;}
            atmosphere.advance(dt);
            if session.creative() && is_key_pressed(KeyCode::T) {atmosphere.time=(atmosphere.time+0.125).rem_euclid(1.);}
            if session.creative() && is_key_pressed(KeyCode::R) {
                world.ensure_near((0,0));player=Player::new(&world);
                let _=world.stream((0,0));meshes=ChunkMeshes::new(&world);
            }
            let input=vec2(key(KeyCode::D)-key(KeyCode::A),key(KeyCode::W)-key(KeyCode::S));
            let fall=player.update(&world,dt,input,is_key_pressed(KeyCode::Space),is_key_down(KeyCode::LeftShift),is_key_down(KeyCode::Space),is_key_down(KeyCode::LeftControl));
            if !session.creative(){
                session.vitals.update(dt,world.submerged(player.eye()),input.length_squared()>0.,is_key_down(KeyCode::LeftShift),fall);
                mobs.update(&world,&player,&mut session.vitals,dt,atmosphere.daylight()<0.30);
            }
            for (i,k) in keys.iter().enumerate() { if is_key_pressed(*k) { selected=i; } }
            let wheel=mouse_wheel().1;
            if wheel!=0. { selected=(selected as i32-wheel.signum() as i32).rem_euclid(HOTBAR.len() as i32) as usize; }
            let ate=!session.creative()&&is_key_pressed(KeyCode::F)&&session.inventory.item(selected).map(|item|session.vitals.eat(item)).unwrap_or(false);
            if ate{session.inventory.take_one(selected);}
            let attacked=!session.creative()&&is_mouse_button_pressed(MouseButton::Left)&&mobs.hit(&world,&player,&mut session.inventory,selected);
            if attacked{mining=None;}
            else if let Some(hit)=raycast(&world,player.eye(),player.direction(),6.0) {
                if hit.block.y>0 && (if session.creative(){is_mouse_button_pressed(MouseButton::Left)}else{is_mouse_button_down(MouseButton::Left)}) {
                    let block=world.get(hit.block);
                    let tool=if session.creative(){None}else{session.inventory.item(selected)};
                    let progress=match mining {Some((p,t,v)) if p==hit.block&&t==tool=>v,_=>0.};
                    let progress=if session.creative(){1.}else{progress+dt/inventory::mining_seconds(block,tool)};
                    if progress>=1.&&world.smooth()&&session.creative()&&brush>0&&crate::terrain::natural(block){
                        let points=crate::terrain::excavation(&world,hit.block,brush);
                        for &p in &points{world.set(p,Block::Air);}
                        meshes.changed_many(&world,&points);
                        mining=None;
                    }else if progress>=1.{
                        let drop=inventory::drop_for(block,tool);
                        let accepted=session.creative()||drop.map(|i|session.inventory.insert(i,1)).unwrap_or(true);
                        if accepted&&world.set(hit.block,Block::Air){
                            meshes.changed(&world,hit.block);
                            if !session.creative(){session.inventory.wear(selected);}
                        }
                        mining=None;
                    }else{mining=Some((hit.block,tool,progress));}
                }else{
                    mining=None;
                    if is_mouse_button_pressed(MouseButton::Right){
                        if !session.creative() && matches!(world.get(hit.block),Block::CraftingTable|Block::Furnace){
                            inventory_open=true;active=false;capture(false);
                        }else if let Some(block)=session.block(selected){
                            let p=hit.block+hit.normal;
                            if hit.normal!=IVec3::ZERO&&World::inside(p)&&!world.get(p).is_solid()&&!player.intersects(p)&&world.set(p,block){
                                meshes.changed(&world,p);if !session.creative(){session.inventory.take_one(selected);}
                            }
                        }
                    }
                }
            }else{mining=None;}
        }
        if !session.creative()&&session.vitals.dead()&&active{
            active=false;inventory_open=false;capture(false);mining=None;
            if let Err(e)=save::write(&path,&save::Save::capture(&name,&world,&player,atmosphere.time,selected,&session)){message=format!("Save failed: {}",e);}
        }
        skip_input=false;
        if active && get_time()-last_save>=15. {
            message=match save::write(&path,&save::Save::capture(&name,&world,&player,atmosphere.time,selected,&session)){
                Ok(())=>"Autosaved.".into(),Err(e)=>format!("Save failed: {}",e)
            };
            last_save=get_time();
        }
        let center=chunk_key(player.feet.x.floor() as i32,player.feet.z.floor() as i32);
        let changes=world.stream(center);
        meshes.sync(&world,changes);
        horizon.update(&world,&meshes.atlas,center,graphics.view);
        let range=(graphics.view*world::CHUNK) as f32;
        let direction=player.direction();
        let eye=player.eye();
        let underwater=world.submerged(eye);
        clear_background(atmosphere.backdrop(underwater));
        set_camera(&Camera3D{position:eye,target:eye+player.direction(),up:Vec3::Y,fovy:fov.to_radians(),z_near:0.12,z_far:range*2.2+80.,..Default::default()});
        if !underwater{atmosphere.celestial(eye,range,graphics);}
        atmosphere.begin(eye,underwater,false,range,graphics);
        let draw_range=if underwater{32.}else{range};
        if !underwater{horizon.draw(&meshes,eye,direction,range);}
        meshes.draw(eye,direction,draw_range);
        atmosphere.end();
        if !session.creative(){mobs.draw();}
        if let Some(hit)=raycast(&world,eye,player.direction(),6.) {
            draw_cube_wires(hit.block.as_vec3()+Vec3::splat(0.5),Vec3::splat(1.006),BLACK);
        }
        atmosphere.begin(eye,underwater,true,range,graphics);
        meshes.draw_water(eye,direction,draw_range);
        atmosphere.end();
        set_default_camera();
        if underwater{draw_rectangle(0.,0.,screen_width(),screen_height(),Color::new(0.02,0.22,0.34,0.11));}
        hud(&player,selected,world.count(),horizon.count(),graphics.view,&meshes.atlas,&atmosphere,underwater,&session,mining.map(|(_,_,v)|v));
        if world.smooth()&&session.creative(){
            let label=if brush==0{"G: excavation brush | Single".to_string()}else{format!("G: excavation brush | Radius {}",brush)};
            draw_text(&label,14.,screen_height()-12.,17.,WHITE);
        }
        if active && message.starts_with("Save failed"){draw_text("Save failed! Pause to retry.",12.,screen_height()-95.,20.,ORANGE);}
        if !session.creative()&&session.vitals.dead(){
            draw_rectangle(0.,0.,screen_width(),screen_height(),Color::new(0.20,0.02,0.02,0.78));
            let x=screen_width()/2.-150.;let y=screen_height()/2.-80.;
            draw_text("YOU DIED",x+42.,y,42.,WHITE);
            draw_text("Your inventory is retained in this prototype.",x-20.,y+29.,18.,LIGHTGRAY);
            if menu::button(x,y+50.,300.,45.,"Respawn",true){
                world.ensure_near((0,0));player=Player::new(&world);let _=world.stream((0,0));meshes=ChunkMeshes::new(&world);
                session.vitals=survival::Vitals::default();mobs=survival::Mobs::new();inventory_open=false;
                active=true;capture(true);skip_input=true;
                if let Err(e)=save::write(&path,&save::Save::capture(&name,&world,&player,atmosphere.time,selected,&session)){message=format!("Save failed: {}",e);}
            }
            if menu::button(x,y+105.,300.,45.,"Save & return to menu",true){
                match save::write(&path,&save::Save::capture(&name,&world,&player,atmosphere.time,selected,&session)){
                    Ok(())=>{capture(false);return;},Err(e)=>message=format!("Save failed: {}",e)
                }
            }
            if message.starts_with("Save failed"){draw_text("Save failed. Retry or respawn.",x,y+172.,18.,ORANGE);}
        }else if inventory_open{
            let table=inventory::nearby_table(&world,player.eye());
            let furnace=inventory::nearby_furnace(&world,player.eye());
            inventory::panel(&mut session.inventory,&meshes.atlas,table,furnace,&mut swap,&mut recipe_page);
        }else if graphics_open{
            if menu::graphics_panel(graphics,startup_msaa,&mut graphics_message){graphics_open=false;}
        }else if !active{
            let action=menu::pause(&name,&message,fov,sensitivity);
            match action{
                menu::PauseAction::Resume=>{active=true;capture(true);skip_input=true;}
                menu::PauseAction::Save|menu::PauseAction::Exit=>{
                    match save::write(&path,&save::Save::capture(&name,&world,&player,atmosphere.time,selected,&session)){
                        Ok(())=>{
                            last_save=get_time();message="World saved.".into();
                            if matches!(action,menu::PauseAction::Exit){capture(false);return;}
                        }
                        Err(e)=>message=format!("Save failed: {}",e)
                    }
                }
                menu::PauseAction::Graphics=>{graphics_open=true;graphics_message.clear();}
                menu::PauseAction::None=>{}
            }
        }
        next_frame().await;
    }
}

fn hud(p:&Player,selected:usize,chunks:usize,lod:usize,view:i32,atlas:&Atlas,atmosphere:&Atmosphere,underwater:bool,session:&Session,progress:Option<f32>) {
    let w=screen_width(); let h=screen_height();
    let cx=w/2.; let cy=h/2.;
    draw_line(cx-7.,cy,cx+7.,cy,3.,BLACK); draw_line(cx,cy-7.,cx,cy+7.,3.,BLACK);
    draw_line(cx-6.,cy,cx+6.,cy,1.,WHITE); draw_line(cx,cy-6.,cx,cy+6.,1.,WHITE);
    draw_rectangle(12.,12.,365.,98.,Color::new(0.,0.,0.,0.57));
    draw_text(&format!("RUSTCRAFT  /  {}",session.mode.label()),22.,34.,21.,WHITE);
    draw_text(&format!("XYZ {:.1} {:.1} {:.1} | {} FPS",p.feet.x,p.feet.y,p.feet.z,get_fps()),22.,55.,17.,WHITE);
    draw_text(&format!("Chunks: {} + {} LOD | {}",chunks,lod,atmosphere.label()),22.,76.,17.,WHITE);
    draw_text(&format!("View: {} blocks",view*world::CHUNK),22.,96.,17.,WHITE);
    if underwater {draw_text("UNDERWATER | SPACE ascend / CTRL dive",18.,123.,19.,WHITE);}
    if !session.creative(){survival::hud(&session.vitals,18.,132.,underwater);}
    let slot=(w/10.).min(58.);
    let start=cx-slot*HOTBAR.len() as f32/2.;
    let y=h-slot-22.;
    for (i,b) in HOTBAR.iter().enumerate() {
        let x=start+i as f32*slot;
        draw_rectangle(x+1.,y,slot-2.,slot,Color::new(0.05,0.07,0.09,0.82));
        draw_rectangle_lines(x+1.,y,slot-2.,slot,if i==selected{3.}else{1.},if i==selected{WHITE}else{GRAY});
        if session.creative(){atlas.icon(*b,x+slot*0.22,y+slot*0.23,slot*0.56);}else if let Some(s)=session.inventory.slots[i]{inventory::icon(atlas,s,x+slot*0.20,y+slot*0.18,slot*0.60);}
        draw_text(&(i+1).to_string(),x+5.,y+14.,15.,WHITE);
    }
    let name=if session.creative(){HOTBAR[selected].name()}else{session.inventory.item(selected).map(Item::name).unwrap_or("Empty hand")};
    if let Some(v)=progress{draw_rectangle(cx-35.,cy+15.,70.,5.,DARKGRAY);draw_rectangle(cx-35.,cy+15.,70.*v.clamp(0.,1.),5.,GREEN);}
    let size=measure_text(name,None,23,1.);
    draw_text(name,cx-size.width/2.,y-10.,23.,WHITE);
}
