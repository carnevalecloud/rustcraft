use serde::{Serialize,Deserialize};
use macroquad::prelude::*;
use crate::{world::{Block as Voxel,HOTBAR,World},visual::Atlas,menu::button};
pub const SLOTS:usize=32;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize,Default)]
pub enum Mode{#[default] Creative,Survival}
impl Mode{pub fn label(self)->&'static str{match self{Self::Creative=>"Creative",Self::Survival=>"Survival"}}}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub enum Item{Block(Voxel),Stick,Coal,RawIron,RawGold,Diamond,WoodPick,StonePick,WoodAxe,StoneAxe,WoodShovel,StoneShovel}
impl Item{
    pub fn name(self)->&'static str{match self{Self::Block(b)=>b.name(),Self::Stick=>"Stick",Self::Coal=>"Coal",Self::RawIron=>"Raw iron",Self::RawGold=>"Raw gold",Self::Diamond=>"Diamond",Self::WoodPick=>"Wood pickaxe",Self::StonePick=>"Stone pickaxe",Self::WoodAxe=>"Wood axe",Self::StoneAxe=>"Stone axe",Self::WoodShovel=>"Wood shovel",Self::StoneShovel=>"Stone shovel"}}
    pub fn durability(self)->u16{match self{Self::WoodPick|Self::WoodAxe|Self::WoodShovel=>59,Self::StonePick|Self::StoneAxe|Self::StoneShovel=>131,_=>0}}
    fn limit(self)->u16{if self.durability()>0{1}else{64}}
    fn valid(self)->bool{!matches!(self,Self::Block(Voxel::Air|Voxel::Water))}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
pub struct Stack{pub item:Item,pub count:u16,pub durability:u16}
#[derive(Debug,Clone,Serialize,Deserialize)]
pub struct Inventory{pub slots:Vec<Option<Stack>>}
impl Default for Inventory{fn default()->Self{Self{slots:vec![None;SLOTS]}}}
impl Inventory{
    pub fn valid(&self)->bool{self.slots.len()==SLOTS&&self.slots.iter().flatten().all(|s|s.item.valid()&&s.count>0&&s.count<=s.item.limit()&&(if s.item.durability()==0{s.durability==0}else{s.durability>0&&s.durability<=s.item.durability()}))}
    pub fn count(&self,item:Item)->u16{self.slots.iter().flatten().filter(|s|s.item==item).map(|s|s.count).sum()}
    pub fn insert(&mut self,item:Item,count:u16)->bool{
        let mut copy=self.clone();let mut remaining=count;
        if item.durability()==0{for s in copy.slots.iter_mut().flatten(){if s.item==item{let n=remaining.min(64-s.count);s.count+=n;remaining-=n;}}}
        for slot in &mut copy.slots{if remaining==0{break;}if slot.is_none(){let n=remaining.min(item.limit());*slot=Some(Stack{item,count:n,durability:item.durability()});remaining-=n;}}
        if remaining>0{false}else{*self=copy;true}
    }
    pub fn remove(&mut self,item:Item,count:u16)->bool{
        if self.count(item)<count{return false;}
        let mut remaining=count;
        for slot in &mut self.slots{if let Some(s)=slot{if s.item==item{let n=remaining.min(s.count);remaining-=n;s.count-=n;if s.count==0{*slot=None;}}}if remaining==0{break;}}
        true
    }
    pub fn take_one(&mut self,i:usize){if let Some(s)=&mut self.slots[i]{s.count-=1;if s.count==0{self.slots[i]=None;}}}
    pub fn wear(&mut self,i:usize){if let Some(s)=&mut self.slots[i]{if s.durability>0{s.durability-=1;if s.durability==0{self.slots[i]=None;}}}}
    pub fn item(&self,i:usize)->Option<Item>{self.slots.get(i).copied().flatten().map(|s|s.item)}
}
#[derive(Debug,Clone,Default,Serialize,Deserialize)]
pub struct Session{pub mode:Mode,pub inventory:Inventory}
impl Session{
    pub fn new(mode:Mode)->Self{Self{mode,inventory:Inventory::default()}}
    pub fn creative(&self)->bool{self.mode==Mode::Creative}
    pub fn block(&self,i:usize)->Option<Voxel>{if self.creative(){Some(HOTBAR[i])}else{match self.inventory.item(i){Some(Item::Block(b))=>Some(b),_=>None}}}
}
pub struct Recipe{pub output:Item,pub count:u16,pub inputs:&'static [(Item,u16)],pub table:bool}
use Item::*;
pub const RECIPES:&[Recipe]=&[
    Recipe{output:Block(crate::world::Block::Planks),count:4,inputs:&[(Block(crate::world::Block::Log),1)],table:false},
    Recipe{output:Stick,count:4,inputs:&[(Block(crate::world::Block::Planks),2)],table:false},
    Recipe{output:Block(crate::world::Block::CraftingTable),count:1,inputs:&[(Block(crate::world::Block::Planks),4)],table:false},
    Recipe{output:WoodPick,count:1,inputs:&[(Block(crate::world::Block::Planks),3),(Stick,2)],table:true},
    Recipe{output:StonePick,count:1,inputs:&[(Block(crate::world::Block::Stone),3),(Stick,2)],table:true},
    Recipe{output:WoodAxe,count:1,inputs:&[(Block(crate::world::Block::Planks),3),(Stick,2)],table:true},
    Recipe{output:StoneAxe,count:1,inputs:&[(Block(crate::world::Block::Stone),3),(Stick,2)],table:true},
    Recipe{output:WoodShovel,count:1,inputs:&[(Block(crate::world::Block::Planks),1),(Stick,2)],table:true},
    Recipe{output:StoneShovel,count:1,inputs:&[(Block(crate::world::Block::Stone),1),(Stick,2)],table:true},
];
pub fn craft(inv:&mut Inventory,r:&Recipe,table:bool)->bool{
    if r.table&&!table{return false;}
    let mut copy=inv.clone();for &(i,n) in r.inputs{if !copy.remove(i,n){return false;}}
    if !copy.insert(r.output,r.count){return false;}*inv=copy;true
}
pub fn nearby_table(w:&World,pos:Vec3)->bool{
    let p=pos.floor().as_ivec3();
    for z in -3..=3{for y in -3..=3{for x in -3..=3{let q=p+ivec3(x,y,z);if w.get(q)==crate::world::Block::CraftingTable&&(q.as_vec3()+Vec3::splat(0.5)-pos).length_squared()<=16.{return true;}}}}
    false
}
pub fn drop_for(b:crate::world::Block,tool:Option<Item>)->Option<Item>{
    use crate::world::Block as B;
    let pick=matches!(tool,Some(WoodPick|StonePick));let stone=tool==Some(StonePick);
    match b{B::Air|B::Water=>None,B::Grass=>Some(Block(B::Dirt)),B::Stone if !pick=>None,B::CoalOre if pick=>Some(Coal),B::IronOre if stone=>Some(RawIron),B::GoldOre if stone=>Some(RawGold),B::DiamondOre if stone=>Some(Diamond),B::CoalOre|B::IronOre|B::GoldOre|B::DiamondOre=>None,_=>Some(Block(b))}
}
pub fn mining_seconds(b:crate::world::Block,tool:Option<Item>)->f32{
    use crate::world::Block as B;
    let (base,correct)=match b{
        B::Stone|B::CoalOre|B::IronOre|B::GoldOre|B::DiamondOre=>(3.5,matches!(tool,Some(WoodPick|StonePick))),
        B::Log|B::Planks|B::CraftingTable=>(1.5,matches!(tool,Some(WoodAxe|StoneAxe))),
        B::Dirt|B::Grass|B::Sand|B::Snow=>(0.65,matches!(tool,Some(WoodShovel|StoneShovel))),
        _=>(0.3,false)
    };
    if correct{base/if matches!(tool,Some(StonePick|StoneAxe|StoneShovel)){5.0}else{3.0}}else{base}
}
pub fn icon(atlas:&Atlas,s:Stack,x:f32,y:f32,size:f32){
    match s.item{
        Block(b)=>atlas.icon(b,x,y,size),
        i=>{let c=match i{Coal=>DARKGRAY,RawIron=>LIGHTGRAY,RawGold=>GOLD,Diamond=>SKYBLUE,_ if matches!(i,StonePick|StoneAxe|StoneShovel)=>GRAY,_=>BROWN};
            if i.durability()>0{draw_line(x+size*0.2,y+size*0.9,x+size*0.72,y+size*0.25,size*0.14,BROWN);draw_line(x+size*0.35,y+size*0.16,x+size*0.9,y+size*0.48,size*0.18,c);}
            else if i==Stick{draw_line(x+size*0.2,y+size*0.9,x+size*0.8,y+size*0.1,size*0.18,BROWN);}
            else{draw_rectangle(x+size*0.22,y+size*0.22,size*0.56,size*0.56,c);}
        }
    }
    if s.count>1{draw_text(&s.count.to_string(),x+size*0.48,y+size,16.,WHITE);}
    if s.durability>0{draw_rectangle(x,y+size-3.,size,3.,DARKGRAY);draw_rectangle(x,y+size-3.,size*s.durability as f32/s.item.durability() as f32,3.,GREEN);}
}
pub fn panel(inv:&mut Inventory,atlas:&Atlas,table:bool,swap:&mut Option<usize>,recipe_page:&mut usize){
    let w=screen_width();let h=screen_height();draw_rectangle(0.,0.,w,h,Color::new(0.02,0.04,0.06,0.90));
    let size=((w-32.)/8.).min(51.).min((h-160.)/7.).max(20.);
    let x=(w-size*8.)/2.;let y=64.;
    draw_text("INVENTORY  /  Click two slots to swap",x,35.,23.,WHITE);
    for i in 0..SLOTS{
        let xx=x+(i%8) as f32*size;let yy=y+(i/8) as f32*size;
        draw_rectangle(xx+1.,yy+1.,size-2.,size-2.,Color::new(0.15,0.20,0.23,1.));
        draw_rectangle_lines(xx+1.,yy+1.,size-2.,size-2.,if *swap==Some(i){3.}else{1.},if *swap==Some(i){GOLD}else{GRAY});
        if let Some(s)=inv.slots[i]{icon(atlas,s,xx+size*0.17,yy+size*0.12,size*0.65);}
        let (mx,my)=mouse_position();
        if Rect::new(xx,yy,size,size).contains(vec2(mx,my)){
            if let Some(s)=inv.slots[i]{draw_text(s.item.name(),x,y+4.*size+20.,18.,WHITE);}
            if is_mouse_button_pressed(MouseButton::Left){if let Some(j)=swap.take(){inv.slots.swap(i,j);}else{*swap=Some(i);}}
        }
    }
    let yy=y+4.*size+42.;
    draw_text(if table{"CRAFTING TABLE"}else{"HAND CRAFTING / place a table nearby"},x,yy,19.,LIGHTGRAY);
    let rows=((h-yy-42.)/32.).floor().max(1.) as usize;
    let max=(RECIPES.len()-1)/rows;*recipe_page=(*recipe_page).min(max);
    for i in *recipe_page*rows..((*recipe_page+1)*rows).min(RECIPES.len()){
        let r=&RECIPES[i];let ry=yy+8.+(i-*recipe_page*rows) as f32*32.;
        let inputs=r.inputs.iter().map(|(it,n)|format!("{} {}",n,it.name())).collect::<Vec<_>>().join(" + ");
        let label=format!("{} x{} / {}",r.output.name(),r.count,inputs);
        let enabled=(!r.table||table)&&r.inputs.iter().all(|(it,n)|inv.count(*it)>=*n);
        if button(x,ry,size*8.,29.,&label,enabled){craft(inv,r,table);}
    }
    if button(x,h-32.,72.,28.,"Prev",*recipe_page>0){*recipe_page-=1;}
    if button(x+size*8.-72.,h-32.,72.,28.,"Next",*recipe_page<max){*recipe_page+=1;}
    draw_text("E / Esc: close",x+83.,h-12.,17.,LIGHTGRAY);
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn craft_atomic_and_table_required(){
        let mut inv=Inventory::default();assert!(inv.insert(Block(crate::world::Block::Log),1));
        assert!(craft(&mut inv,&RECIPES[0],false));assert_eq!(inv.count(Block(crate::world::Block::Planks)),4);
        assert!(!craft(&mut inv,&RECIPES[3],false));assert_eq!(inv.count(Block(crate::world::Block::Planks)),4);
    }
    #[test]fn stack_and_durability(){
        let mut inv=Inventory::default();assert!(inv.insert(Coal,65));assert_eq!(inv.slots[0].unwrap().count,64);
        assert!(inv.insert(WoodPick,1));for _ in 0..59{inv.wear(2);}assert!(inv.slots[2].is_none());assert!(inv.valid());
    }
}
