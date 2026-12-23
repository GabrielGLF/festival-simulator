//! Audience wash and atlas tones: art direction without adding lights, entities,
//! materials, texture samples, shader instructions or geometry to the renderer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Scene { #[default] Quiet, Break, Groove, Build, Hold, High, Drop }

#[derive(Clone, Copy)]
pub(super) struct Cue {
    pub scene:Scene,
    pub field:[f32;3],
    pub accent:[f32;3],
    pub energy:f32,
    pub impact:f32,
    pub drop_edge:bool,
    pub reset:bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Wash {
    pub main:[f32;3],
    pub foreground:[f32;3],
    pub arms_alpha:f32,
}
impl Default for Wash {
    fn default()->Self{Self{main:[0.42,0.39,0.43],foreground:[0.34,0.34,0.39],arms_alpha:0.40}}
}

fn normalized(v:f32)->f32 {if v.is_finite(){v.clamp(0.0,1.0)}else{0.0}}
fn lerp(a:f32,b:f32,t:f32)->f32{a+(b-a)*t}
fn quant(v:f32)->f32 {(v*96.0).round()/96.0}
pub(super) fn target(c:Cue)->Wash {
    let e=normalized(c.energy);
    let impact=if c.scene==Scene::Drop && !c.reset {normalized(c.impact)}else{0.0};
    // A neutral slate/warm backlight stays beneath the saturated stage colors.
    // Never make a red or blue show erase faces/heads on its opposite channels.
    let (floor,color_gain,accent_gain,arms_alpha): (f32,f32,f32,f32)=match c.scene {
        Scene::Quiet=>(0.25,0.04,0.05,0.26),
        Scene::Break=>(0.43,0.17,0.10,0.49),
        Scene::Groove=>(0.46+e*0.08,0.24,0.11,0.72),
        Scene::Build=>(0.47+e*0.09,0.27,0.11,0.76),
        Scene::Hold=>(0.33,0.08,0.07,0.49),
        Scene::High=>(0.47+e*0.04,0.22,0.105,0.82),
        Scene::Drop=>(0.49+e*0.04+0.075*impact,0.20,0.105,0.82),
    };
    let neutral=[0.0,0.006,0.040];
    let ceiling=if matches!(c.scene,Scene::High|Scene::Drop){0.89}else{0.94};
    let main=core::array::from_fn(|i|{
        let stage=normalized(c.field[i]);let acc=normalized(c.accent[i]);
        (floor+neutral[i]+stage*color_gain+acc*accent_gain).min(ceiling)
    });
    // Foreground figures remain a little darker and less saturated, retaining
    // depth and separating individual shoulders from the bright stage.
    let near_gain=if matches!(c.scene,Scene::High|Scene::Drop){0.74}else{0.82};
    let foreground=core::array::from_fn(|i| (main[i]*near_gain+0.028+neutral[i]*0.22).clamp(0.0,0.85));
    Wash {main,foreground,arms_alpha}
}

/// Preserve the old material layout. Smooth changes continuously but publish
/// quantized tints at most 12.5 Hz, plus immediate musical state transitions.
/// This avoids forced material asset rebuilds on every individual kick.
#[derive(Default)]
pub(super) struct WashState{
    smooth:Wash,
    published:Wash,
    elapsed:f32,
    scene:Option<Scene>,
}
impl WashState{
    pub fn update(&mut self,c:Cue,dt:f32)->Wash{
        let dt=dt.clamp(0.0,0.05);
        let desired=target(c);
        let first=self.scene.is_none();
        let changed=self.scene!=Some(c.scene);
        self.scene=Some(c.scene);
        let k=if first||c.reset{1.0}else if c.drop_edge&&c.scene==Scene::Drop{0.72}else{
            let rate=if c.scene==Scene::Quiet||c.scene==Scene::Hold{10.0}else{7.0};
            (rate*dt).min(1.0)
        };
        for i in 0..3 {
            self.smooth.main[i]=lerp(self.smooth.main[i],desired.main[i],k);
            self.smooth.foreground[i]=lerp(self.smooth.foreground[i],desired.foreground[i],k);
        }
        self.smooth.arms_alpha=lerp(self.smooth.arms_alpha,desired.arms_alpha,k);
        self.elapsed+=dt;
        if changed||first||c.reset||c.drop_edge||self.elapsed>=0.08{
            self.elapsed=0.0;
            self.published=Wash{
                main:self.smooth.main.map(quant),
                foreground:self.smooth.foreground.map(quant),
                arms_alpha:quant(self.smooth.arms_alpha),
            };
        } 
        self.published
    }
}

/// Baked linear vertex exposure for the original audience cards. The
/// distant front rows get more of the stage wash; the camera-near
/// silhouettes remain subdued. No new vertices, lights or shader cost.
pub(super) fn vertex_gain(z:f32, foreground:bool)->f32 {
    let depth=normalized((z+19.0)/62.0);
    if foreground { 2.10-0.14*depth } else { 2.82-0.36*depth }
}

/// Keep the horizontal impostor card inside the head, not across the
/// neck/shoulder span. Otherwise an overhead wash exposes wide dark bars
/// protruding from the silhouettes when viewed from the ground.
pub(super) fn head_radius(variant:usize)->f32 {
    [0.105,0.095,0.11,0.10,0.115,0.092,0.108,0.098][variant%8]
}
pub(super) fn head_cap(variant:usize)->(f32,f32,f32) {
    let radius=head_radius(variant);
    // Same normalized ellipse and depth ratio as the two vertical cards.
    (0.915,radius,radius*0.60)
}

/// Baked luminance details. Neither function touches the atlas alpha mask.
/// The silhouette remains strongest at the shoulder/head rim and has a
/// readable cloth interior instead of being a solid black cutout.
pub(super) fn body_shade(u:f32,v:f32,rim:f32,top:f32,variant:usize)->f32{
    let side=(1.0-(u-0.5).abs()*1.55).clamp(0.0,1.0);
    let shoulder=(1.0-(v-0.78).abs()*5.0).clamp(0.0,1.0);
    let head=(1.0-(v-0.92).abs()*9.0).clamp(0.0,1.0);
    let cloth=[0.02,-0.015,0.035,0.0,0.01,-0.025,0.04,-0.01][variant%8];
    let base=0.235+0.075*v+0.055*side+0.035*shoulder+0.035*head+cloth;
    (base+rim*top*0.64).clamp(0.0,1.0)
}
pub(super) fn arm_shade(v:f32,rim:f32,top:f32)->f32{
    (0.24+0.11*v+0.64*rim*top).clamp(0.0,1.0)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn cue(scene:Scene,field:[f32;3])->Cue{Cue{scene,field,accent:[0.04,0.20,0.72],energy:0.88,impact:0.0,drop_edge:false,reset:false}}
    fn lin(v:f32)->f32{if v<=0.04045{v/12.92}else{((v+0.055)/1.055).powf(2.4)}}
    fn luma(rgb:[f32;3])->f32{lin(rgb[0])*0.2126+lin(rgb[1])*0.7152+lin(rgb[2])*0.0722}
    #[test] fn deep_red_blue_do_not_erase_audience_channels(){
        for f in [[1.0,0.0,0.0],[0.0,0.0,1.0],[0.0,1.0,0.0]]{
            let t=target(cue(Scene::Groove,f));
            assert!(t.main.iter().all(|v|*v>0.44&&*v<=0.94));
            assert!(t.foreground.iter().all(|v|*v>=0.34&&*v<0.86));
            assert_ne!(t.main,t.foreground);
        }
    }
    #[test] fn musical_contrast_and_false_drop(){
        let f=[1.0,0.01,0.05];
        let q=target(cue(Scene::Quiet,f));let b=target(cue(Scene::Break,f));let h=target(cue(Scene::Hold,f));
        let hit=target(Cue{impact:1.0,drop_edge:true,..cue(Scene::Drop,f)});
        assert!(luma(q.main)<luma(h.main)&&luma(h.main)<luma(b.main)&&luma(b.main)<luma(hit.main));
        let faked=target(Cue{impact:1.0,drop_edge:true,..cue(Scene::Hold,f)});
        assert_eq!(h,faked);
    }
    #[test] fn atlas_core_is_lifted_and_rim_preserved(){
        for i in 0..8{
            let core=body_shade(0.5,0.7,0.0,0.5,i);
            let rim=body_shade(0.5,0.7,1.0,0.95,i);
            assert!((0.28..0.48).contains(&core));assert!(rim>core+0.55&&rim<=1.0);
        }
        assert!(arm_shade(0.75,0.0,0.8)>0.30);assert!(arm_shade(0.75,1.0,0.8)>0.75);
    }
    #[test] fn estimated_core_light_lifts_black_silhouettes(){
        // Same linear texture × vertex × material-tint path as stock shader.
        let f=[1.0,0.0,0.0];
        let old_rgb=[0.10+0.62*f[0],0.018+0.34*f[1],0.022+0.36*f[2]];
        let old=lin(0.07195)*0.16*luma(old_rgb);
        let next=lin(body_shade(0.5,0.7,0.0,0.5,0))*0.16*1.35*luma(target(cue(Scene::Groove,f)).main);
        assert!(next>old*12.0);
    }
    #[test] fn audience_exposure_has_depth_and_preserves_quiet_contrast(){
        let front=vertex_gain(-19.0,false);
        let rear=vertex_gain(43.0,false);
        let fg=vertex_gain(43.0,true);
        assert!(front>rear&&rear>fg&&fg>1.35);
        // Actual existing vertex colours are linear. Even the brightest
        // spectator's authored 0.20 tint and lum range stay below 1.
        assert!(0.20*1.12*1.05*1.08*front<0.75);
        for z in [-30.0,-19.0,0.0,43.0,60.0,f32::NAN] {
            assert!((1.9..=2.82).contains(&vertex_gain(z,true)));
            assert!((2.45..=2.82).contains(&vertex_gain(z,false)));
        }
        // Retain the original black-out silhouette despite the new baked
        // gain. Breakdown and drop now reveal the people rather than just
        // the illuminated stage. This is a linear math test, not a pixel claim.
        let f=[1.0,0.0,0.0];
        let q=target(cue(Scene::Quiet,f));
        let old_quiet=[0.33+0.06+0.06*0.04,0.336+0.06*0.20,0.37+0.06*0.72];
        assert!((0.8..1.3).contains(&(front*luma(q.main)/(1.35*luma(old_quiet)))));
        assert!(luma(target(cue(Scene::Break,f)).main)*rear > luma(q.main)*front*1.6);
    }
    #[test] fn head_cap_fits_both_vertical_cards(){
        for variant in 0..8 {
            let (y,x,z)=head_cap(variant);
            assert_eq!(y,0.915);
            assert!((0.09..=0.12).contains(&x));
            assert!((0.054..=0.072).contains(&z));
            assert!((z/x-0.60).abs()<1e-6);
            assert_eq!(x,head_radius(variant));
        }
    }
    #[test] fn drop_retains_contrast_without_overexposing_near_silhouettes(){
        for f in [[1.0,0.0,0.0],[0.0,1.0,0.0],[0.0,0.0,1.0],[1.0;3]] {
            let b=target(cue(Scene::Break,f));
            let d=target(Cue{impact:1.0,..cue(Scene::Drop,f)});
            assert!(luma(d.main)>luma(b.main)*1.25);
            assert!(d.main.iter().all(|v|*v<=0.90));
            assert!(luma(d.foreground)<luma(d.main)*0.70);
        }
    }
    #[test] fn bounded_upload_cadence_even_with_changing_signal(){
        let mut s=WashState::default();let mut prior=s.update(cue(Scene::Groove,[1.0,0.0,0.0]),1.0/60.0);
        let mut changes=0;
        for i in 0..60{let f=i as f32/60.0;let now=s.update(cue(Scene::Groove,[f,1.0-f,0.4]),1.0/60.0);
            if now!=prior{changes+=1;prior=now;}}
        assert!(changes<=13&&changes>=3);
    }
}
