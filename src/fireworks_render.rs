//! One fixed-topology additive mesh: camera-facing tapered paths and hot cores.
//! Same vertex streaming path as the existing laser rig; no per-ember entities.
use super::*;
use super::firework_canvas::{Display, Style, Stroke, SLOTS, STARS};
#[path = "firework_smoke.rs"]
mod firework_smoke;

const VERTS:usize=12;
const ATLAS:u32=firework_smoke::WIDTH;
const HALF:u32=firework_smoke::TILE;

fn atlas()->Image {
    let mut out=Vec::with_capacity((ATLAS*HALF*4)as usize);
    for y in 0..HALF {
        let v=2.0*y as f32/(HALF-1)as f32-1.0;
        for x in 0..ATLAS {
            let u=2.0*(x%HALF)as f32/(HALF-1)as f32-1.0;
            let a=if x<HALF {
                let r2=u*u+v*v;
                ((-11.0*r2).exp()+0.38*(-4.5*r2).exp())*(1.0-smooth01(0.60,1.0,r2))
            } else if x<HALF*2 {
                ((-9.0*u*u).exp()+0.27*(-4.2*u*u).exp())*(1.0-smooth01(0.72,1.0,u.abs()))*(0.82+0.18*(y as f32*1.43).sin().abs())
            } else {
                firework_smoke::alpha(u,v)
            };
            out.extend_from_slice(&[255,255,255,(a.clamp(0.0,1.0)*255.0)as u8]);
        }
    }
    Image::new(Extent3d{width:ATLAS,height:HALF,depth_or_array_layers:1},TextureDimension::D2,out,
        TextureFormat::Rgba8UnormSrgb,RenderAssetUsages::default())
}
fn mesh()->Mesh{
    let mut soup=Soup::default();
    let (u0,u1)=firework_smoke::tile_uv(1);
    let v0=0.5/HALF as f32;let v1=1.0-v0;
    for i in 0..SLOTS {
        let b=(i*VERTS)as u32;
        for k in 0..4 {
            for u in [u0,u1] {
                soup.pos.push([0.0,-10.0,0.0]); soup.color.push([0.0;4]);
                soup.uv.push([u,(k as f32+0.5)/4.0]);
            }
        }
        for k in 0..3u32 {
            let e=b+k*2; soup.idx.extend_from_slice(&[e,e+1,e+2,e+2,e+1,e+3]);
        }
        // The two reserved residual smoke slots per shell use the
        // extra wispy tile; every spark/launch halo stays on tile 0.
        let local=i%(STARS+3);
        let (h0,h1)=firework_smoke::tile_uv(if local==1||local==2{2}else{0});
        for uv in [[h0,v0],[h1,v0],[h1,v1],[h0,v1]]{
            soup.pos.push([0.0,-10.0,0.0]); soup.color.push([0.0;4]); soup.uv.push(uv);
        }
        soup.idx.extend_from_slice(&[b+8,b+9,b+10,b+10,b+11,b+8]);
    }
    soup.finish(false,true,true)
}
#[derive(Component)]
pub(super) struct FireworksVisual;
pub(super) fn spawn(commands:&mut Commands,meshes:&mut Assets<Mesh>,materials:&mut Assets<StandardMaterial>,
    images:&mut Assets<Image>)->Handle<Mesh> {
    let m=meshes.add(mesh()); crate::vertex_stream::register(&m);
    let material=materials.add(additive_vertex_mat(Some(images.add(atlas()))));
    commands.spawn((FireworksVisual,DynMesh{mesh:m.clone()},Mesh3d(m.clone()),MeshMaterial3d(material),
        Transform::default(),Visibility::Hidden,NoFrustumCulling));
    m
}

fn put(pos:&mut[[f32;3]],color:&mut[[f32;4]],slot:usize,p:Stroke,camera:Vec3) {
    let b=slot*VERTS;
    let path=p.path.map(Vec3::from_array);
    let head=path[3];
    let view=(camera-head).normalize_or_zero();
    let view=if view.length_squared()>0.01{view}else{Vec3::Z};
    let mut right=Vec3::Y.cross(view).normalize_or_zero();
    if right.length_squared()<0.01{right=Vec3::X;}
    let up=view.cross(right).normalize_or_zero();
    let widths=[0.30,0.65,0.90,1.0];
    for i in 0..4 {
        let tangent=(path[(i+1).min(3)]-path[i.saturating_sub(1)]).normalize_or_zero();
        let side=tangent.cross(view).normalize_or_zero();
        let side=if side.length_squared()<0.01{right}else{side};
        let wide=p.width*widths[i];
        let a=path[i]-side*wide;let c=path[i]+side*wide;
        let rgb=p.colors[i]; let rgba=[rgb[0],rgb[1],rgb[2],p.alpha[i]];
        pos[b+i*2]=a.to_array();pos[b+i*2+1]=c.to_array();
        color[b+i*2]=rgba;color[b+i*2+1]=rgba;
    }
    let r=right*p.head_size;let u=up*p.head_size;
    let rgb=p.head_color;let c=[rgb[0],rgb[1],rgb[2],p.head_alpha];
    for (i,corner) in [head-r-u,head+r-u,head+r+u,head-r+u].into_iter().enumerate(){
        pos[b+8+i]=corner.to_array();color[b+8+i]=c;
    }
}
#[derive(Default)]
pub(super) struct State{
    pub display:Display, was_active:bool, fixture:Option<Option<(Style,f32)>>,
}
impl State {
    pub fn render(&mut self,meshes:&mut Assets<Mesh>,handle:&Handle<Mesh>,camera:Vec3,
        music:&Music,trigger:bool,dt:f32) -> bool {
        let fixture=*self.fixture.get_or_insert_with(||{
            let kind=crate::qa_value("firework").as_deref().and_then(Style::parse)?;
            let age=crate::qa_value("firework-age").and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()).unwrap_or(2.2).clamp(0.0,5.0);
            Some((kind,age))
        });
        if let Some((kind,age))=fixture {
            if !self.display.active(){self.display.start(0.49,Some(kind));}
            self.display.seek(age);
        } else {
            if music.resuming_view||!music.playing{self.display.clear();}
            else if music.silence_stage>=2{self.display.cancel_unstarted();}
            else if trigger && !music.silence && !self.display.active(){
                self.display.start(60.0/music.bpm.max(1.0),None);
            }
            self.display.advance(dt);
        }
        let active=self.display.active();
        if !active && !self.was_active{return false;}
        if let Some((pos,col))=dyn_pos_color(meshes,handle){
            pos.fill([0.0,-10.0,0.0]);col.fill([0.0;4]);
            self.display.visit(|i,p|put(pos,col,i,p,camera));
        }
        self.was_active=active;
        active
    }
}
