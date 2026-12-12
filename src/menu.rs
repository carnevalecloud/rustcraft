use macroquad::prelude::*;
use std::path::PathBuf;
use crate::save;
use crate::inventory::Mode;

pub fn button(x:f32,y:f32,w:f32,h:f32,label:&str,enabled:bool)->bool {
    let (mx,my)=mouse_position();let hover=Rect::new(x,y,w,h).contains(vec2(mx,my));
    let c=if !enabled{Color::new(0.12,0.16,0.18,1.)}else if hover{Color::new(0.26,0.49,0.30,1.)}else{Color::new(0.15,0.28,0.19,1.)};
    draw_rectangle(x,y,w,h,c);draw_rectangle_lines(x,y,w,h,1.,Color::new(0.39,0.57,0.40,1.));
    let t=measure_text(label,None,20,1.);draw_text(label,x+(w-t.width)/2.,y+(h+t.height)/2.-2.,20.0,if enabled{WHITE}else{GRAY});
    enabled&&hover&&is_mouse_button_pressed(MouseButton::Left)
}
fn field(x:f32,y:f32,w:f32,label:&str,value:&mut String,focused:bool,max:usize)->bool{
    draw_text(label,x,y-7.,18.,LIGHTGRAY);
    draw_rectangle(x,y,w,38.,Color::new(0.08,0.12,0.15,1.));
    draw_rectangle_lines(x,y,w,38.,if focused{2.}else{1.},if focused{GREEN}else{GRAY});
    if focused{
        if is_key_pressed(KeyCode::Backspace){value.pop();}
        while let Some(c)=get_char_pressed(){if !c.is_control()&&value.chars().count()<max{value.push(c);}}
    }
    let mut shown=value.clone();while measure_text(&shown,None,21,1.).width>w-18.&&!shown.is_empty(){shown.remove(0);}
    draw_text(&shown,x+9.,y+26.,21.0,WHITE);
    let (mx,my)=mouse_position();
    Rect::new(x,y,w,38.).contains(vec2(mx,my))&&is_mouse_button_pressed(MouseButton::Left)
}
pub enum Action{Create(String,u32,Mode,bool),Load(PathBuf),Graphics,Quit}
pub struct Menu{
    entries:Vec<save::Entry>,selected:Option<usize>,page:usize,create:bool,confirm:bool,
    name:String,seed:String,mode:Mode,smooth:bool,focus:u8,pub message:String,
}
impl Menu{
    pub fn new()->Self{
        let mut m=Self{entries:vec![],selected:None,page:0,create:false,confirm:false,name:"New World".into(),seed:String::new(),mode:Mode::Survival,smooth:true,focus:0,message:String::new()};
        m.refresh();m
    }
    pub fn refresh(&mut self){
        match save::list(){Ok(v)=>self.entries=v,Err(e)=>{self.message=e.to_string();self.entries.clear();}}
        self.page=0;self.selected=None;self.confirm=false;
    }
    pub fn draw(&mut self)->Option<Action>{
        clear_background(Color::from_rgba(22,34,40,255));
        let w=screen_width();let h=screen_height();let pw=(w-28.).min(620.).max(220.);
        let x=(w-pw)/2.;let mut y=(h*0.08).max(24.);
        draw_text("RUSTCRAFT",x,y+39.,52.,Color::from_rgba(208,239,183,255));
        draw_text("VOXEL SANDBOX  /  0.9.1",x,y+66.,19.,LIGHTGRAY);y+=98.;
        if self.create{
            if field(x,y+15.,pw,"World name",&mut self.name,self.focus==0,48){self.focus=0;}
            if field(x,y+95.,pw,"Seed (number, text, or blank for random)",&mut self.seed,self.focus==1,64){self.focus=1;}
            if is_key_pressed(KeyCode::Tab){self.focus=1-self.focus;}
            if button(x,y+145.,pw,34.,&format!("Mode: {} (click to change)",self.mode.label()),true){self.mode=if self.mode==Mode::Creative{Mode::Survival}else{Mode::Creative};}
            if button(x,y+188.,pw,34.,if self.smooth{"Terrain: Smooth (experimental)"}else{"Terrain: Classic blocks"},true){self.smooth=!self.smooth;}
            if button(x,y+232.,pw,42.,"Create world",!self.name.trim().is_empty()){
                self.create=false;return Some(Action::Create(self.name.trim().into(),save::parse_seed(&self.seed),self.mode,self.smooth));
            }
            if button(x,y+282.,pw,38.,"Back",true)||is_key_pressed(KeyCode::Escape){self.create=false;}
        }else{
            let rows=(((h-y-152.)/48.).floor() as usize).clamp(1,6);
            let max_page=self.entries.len().saturating_sub(1)/rows;self.page=self.page.min(max_page);
            if self.entries.is_empty(){draw_text("No worlds yet. Create your first world!",x,y+29.,23.,LIGHTGRAY);}
            for i in self.page*rows..((self.page+1)*rows).min(self.entries.len()){
                let e=&self.entries[i];
                let yy=y+(i-self.page*rows) as f32*48.;
                let chosen=self.selected==Some(i);
                draw_rectangle(x,yy,pw,43.,if chosen{Color::new(0.23,0.38,0.26,1.)}else{Color::new(0.10,0.15,0.18,1.)});
                let mut title=e.name.clone();while measure_text(&title,None,21,1.).width>pw-22.&&!title.is_empty(){title.pop();}
                draw_text(&title,x+10.,yy+20.,21.0,WHITE);
                let subtitle=e.seed.map(|n|format!("{} | Seed {}",e.mode.label(),n)).unwrap_or("Invalid or unsupported save".into());
                draw_text(&subtitle,x+10.,yy+36.,15.,LIGHTGRAY);
                let (mx,my)=mouse_position();
                if Rect::new(x,yy,pw,43.).contains(vec2(mx,my))&&is_mouse_button_pressed(MouseButton::Left){self.selected=Some(i);self.confirm=false;}
            }
            y+=rows as f32*48.+6.;
            if button(x,y,64.,30.,"Prev",self.page>0){self.page-=1;self.selected=None;self.confirm=false;}
            if button(x+pw-64.,y,64.,30.,"Next",self.page<max_page){self.page+=1;self.selected=None;self.confirm=false;}
            draw_text(&format!("Page {} / {}",self.page+1,max_page+1),x+76.,y+21.,18.,GRAY);y+=38.;
            let bw=(pw-16.)/3.;
            let valid=self.selected.and_then(|i|self.entries.get(i)).map(|e|e.seed.is_some()).unwrap_or(false);
            if button(x,y,bw,38.,"Play",valid){if let Some(i)=self.selected{return Some(Action::Load(self.entries[i].path.clone()));}}
            if button(x+bw+8.,y,bw,38.,"New world",true){self.create=true;self.focus=0;self.confirm=false;}
            if button(x+2.*(bw+8.),y,bw,38.,if self.confirm{"Confirm delete"}else{"Delete"},self.selected.is_some()){
                if self.confirm {
                    if let Some(i)=self.selected{match std::fs::remove_file(&self.entries[i].path){Ok(())=>self.message="World deleted.".into(),Err(e)=>self.message=e.to_string()}}
                    self.refresh();
                }else{self.confirm=true;self.message="Click Confirm delete again to permanently delete this world.".into();}
            }
            if button(x,y+46.,(pw-8.)/2.,34.,"Graphics",true){return Some(Action::Graphics);}
            if button(x+(pw+8.)/2.,y+46.,(pw-8.)/2.,34.,"Quit",true){return Some(Action::Quit);}
        }
        let mut msg=self.message.clone();while measure_text(&msg,None,17,1.).width>pw&&!msg.is_empty(){msg.pop();}
        draw_text(&msg,x,h-13.,17.,Color::from_rgba(240,194,112,255));
        None
    }
}

#[derive(Clone,Copy)]
pub enum PauseAction{Resume,Save,Exit,Graphics,None}
pub fn pause(name:&str,message:&str,fov:&mut f32,sensitivity:&mut f32)->PauseAction{
    let w=screen_width();let h=screen_height();let pw=(w-20.).min(380.);let x=(w-pw)/2.;let y=(h-410.)/2.;
    draw_rectangle(0.,0.,w,h,Color::new(0.025,0.04,0.07,0.80));
    draw_text("PAUSED",x,y+34.,40.,WHITE);
    let mut title=name.to_string();while measure_text(&title,None,20,1.).width>pw&&!title.is_empty(){title.pop();}
    draw_text(&title,x,y+60.,20.,LIGHTGRAY);
    if button(x,y+78.,pw,39.,"Resume",true){return PauseAction::Resume;}
    if button(x,y+125.,pw,39.,"Save now",true){return PauseAction::Save;}
    if button(x,y+172.,pw,39.,"Save & return to menu",true){return PauseAction::Exit;}
    if button(x,y+222.,44.,32.,"-",*fov>50.){*fov=(*fov-5.).max(50.);}
    draw_text(&format!("Vertical FOV: {:.0}",*fov),x+58.,y+245.,19.,WHITE);
    if button(x+pw-44.,y+222.,44.,32.,"+",*fov<100.){*fov=(*fov+5.).min(100.);}
    if button(x,y+260.,44.,32.,"-",*sensitivity>0.5){*sensitivity=(*sensitivity-0.25).max(0.5);}
    draw_text(&format!("Sensitivity: {:.2}x",*sensitivity),x+58.,y+283.,19.,WHITE);
    if button(x+pw-44.,y+260.,44.,32.,"+",*sensitivity<3.){*sensitivity=(*sensitivity+0.25).min(3.);}
    if button(x,y+298.,pw,34.,"Graphics settings",true){return PauseAction::Graphics;}
    let mut msg=message.to_string();while measure_text(&msg,None,17,1.).width>pw&&!msg.is_empty(){msg.pop();}
    draw_text(&msg,x,y+364.,17.,Color::from_rgba(240,194,112,255));
    PauseAction::None
}

fn toggle_row(x:f32,y:f32,w:f32,h:f32,label:&str,value:&mut bool){
    draw_text(label,x,y+h*0.70,19.,WHITE);
    if button(x+w-112.,y,112.,h,if *value{"On"}else{"Off"},true){*value=!*value;}
}
pub fn graphics_panel(g:&mut crate::graphics::Graphics,startup_msaa:i32,message:&mut String)->bool{
    use crate::graphics::{Graphics,Preset};
    let w=screen_width();let h=screen_height();let pw=(w-24.).min(560.);
    let x=(w-pw)/2.;let top=((h-580.)/2.).max(10.);
    let row=((h-top-190.)/8.).clamp(26.,42.);
    draw_rectangle(0.,0.,w,h,Color::new(0.025,0.04,0.07,0.97));
    draw_text("GRAPHICS",x,top+31.,36.,WHITE);
    draw_text(&format!("Quality preset: {}",g.label()),x,top+54.,18.,LIGHTGRAY);
    let bw=(pw-18.)/4.;
    for (i,(p,label)) in [(Preset::Low,"Low"),(Preset::Medium,"Medium"),(Preset::High,"High"),(Preset::Ultra,"Ultra")].into_iter().enumerate(){
        if button(x+i as f32*(bw+6.),top+64.,bw,34.,label,*g!=Graphics::preset(p)){*g=Graphics::preset(p);}
    }
    let mut y=top+109.;
    draw_text("Render distance",x,y+row*0.7,19.,WHITE);
    if button(x+pw-186.,y,36.,row-4.,"-",g.view>crate::world::MIN_VIEW){g.view=(g.view-8).max(crate::world::MIN_VIEW);}
    draw_text(&format!("{} blocks",g.view*crate::world::CHUNK),x+pw-145.,y+row*0.68,18.,WHITE);
    if button(x+pw-36.,y,36.,row-4.,"+",g.view<crate::world::MAX_VIEW){g.view=(g.view+8).min(crate::world::MAX_VIEW);}
    y+=row;
    draw_text("Anti-aliasing (restart)",x,y+row*0.7,19.,WHITE);
    let label=if g.msaa==1{"Off".to_string()}else{format!("{}x MSAA",g.msaa)};
    if button(x+pw-112.,y,112.,row-4.,&label,true){g.msaa=match g.msaa{1=>2,2=>4,4=>8,_=>1};}
    y+=row;
    draw_text("Terrain shading",x,y+row*0.7,19.,WHITE);
    if button(x+pw-112.,y,112.,row-4.,g.shading.label(),true){g.shading=g.shading.next();}
    y+=row;
    toggle_row(x,y,pw,row-4.,"Ambient occlusion",&mut g.ambient_occlusion);y+=row;
    toggle_row(x,y,pw,row-4.,"Atmospheric sky",&mut g.atmospheric_sky);y+=row;
    draw_text("Cloud quality",x,y+row*0.7,19.,WHITE);
    if button(x+pw-112.,y,112.,row-4.,g.clouds.label(),g.atmospheric_sky){g.clouds=g.clouds.next();}y+=row;
    toggle_row(x,y,pw,row-4.,"Water reflections / highlights",&mut g.water_effects);y+=row;
    toggle_row(x,y,pw,row-4.,"Clearer distant fog",&mut g.extended_fog);y+=row;
    let note=if g.msaa!=startup_msaa{"Restart required for MSAA changes."}else{"MSAA requested at startup; other settings apply live."};
    draw_text(note,x,y+17.,15.,LIGHTGRAY);
    if std::env::var("RUSTCRAFT_MSAA").ok().and_then(|v|v.parse::<i32>().ok()).map(|v|matches!(v,1|2|4|8)).unwrap_or(false){
        draw_text("RUSTCRAFT_MSAA environment override is active.",x,y+34.,15.,ORANGE);
    }
    if button(x,y+40.,pw,34.,"Save & back",true)||is_key_pressed(KeyCode::Escape){
        match g.save(){Ok(())=>return true,Err(e)=>*message=format!("Could not save graphics settings: {}",e)}
    }
    if !message.is_empty(){let mut msg=message.clone();while measure_text(&msg,None,15,1.).width>pw&&!msg.is_empty(){msg.pop();}draw_text(&msg,x,(y+91.).min(h-5.),15.,ORANGE);}
    false
}
