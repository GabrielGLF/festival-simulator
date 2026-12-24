//! Existing contemplative aerial shot: a quiet panorama of the entire venue.
//! One camera, no extra render pass, no new scene resources or camera index.
pub(super) const FROM_POS:[f32;3]=[14.0,44.0,120.0];
pub(super) const TO_POS:[f32;3]=[5.0,40.0,114.0];
pub(super) const FROM_LOOK:[f32;3]=[0.0,35.0,-22.0];
pub(super) const TO_LOOK:[f32;3]=[0.0,35.0,-22.0];

#[cfg(test)]
mod tests {
    use super::*;
    fn sub(a:[f32;3],b:[f32;3])->[f32;3]{std::array::from_fn(|i|a[i]-b[i])}
    fn dot(a:[f32;3],b:[f32;3])->f32{a.iter().zip(b).map(|(x,y)|x*y).sum()}
    fn cross(a:[f32;3],b:[f32;3])->[f32;3]{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
    fn norm(a:[f32;3])->[f32;3]{let n=dot(a,a).sqrt();a.map(|x|x/n)}
    fn lerp(a:[f32;3],b:[f32;3],t:f32)->[f32;3]{std::array::from_fn(|i|a[i]+(b[i]-a[i])*t)}
    // Same perspective as the scene camera: vertical 56 degrees, 16:9.
    fn project(pos:[f32;3],look:[f32;3],p:[f32;3])->[f32;2]{
        let f=norm(sub(look,pos));let r=norm(cross(f,[0.0,1.0,0.0]));let u=cross(r,f);
        let d=sub(p,pos);let z=dot(d,f);assert!(z>0.0);
        let h=z*28.0f32.to_radians().tan();
        [dot(d,r)/(h*16.0/9.0),dot(d,u)/h]
    }
    #[test] fn all_venue_landmarks_remain_inside_native_widescreen(){
        // Bounds of stage and dancefloor, ORBIT wheel, both the near
        // coaster track and its station, and rocket scenery.
        let marks=[
            [-52.0,32.0,-39.0],[52.0,32.0,-39.0],
            [-48.0,0.0,29.0],[48.0,0.0,29.0],
            [61.0,27.0,-54.0],[107.0,27.0,-54.0],[84.0,50.0,-54.0],
            [-80.0,25.0,-28.0],[-56.0,5.0,30.0],[-92.0,30.0,-74.0]
        ];
        // The scene's original black-hole center is (0,126,-175),
        // with a shadow radius 30 and a visible disk of radius 74.
        // Include the silhouette apex and horizontal disk extents.
        let sky=[[0.0,156.0,-175.0],[0.0,96.0,-175.0],
                 [-74.0,126.0,-175.0],[74.0,126.0,-175.0]];
        for i in 0..=100{
            let k=i as f32/100.0;
            // Include the existing tiny drift in both directions.
            for drift in [-0.2,0.2]{
                let mut pos=lerp(FROM_POS,TO_POS,k);pos[0]+=drift;pos[1]+=drift*0.3;
                let look=lerp(FROM_LOOK,TO_LOOK,k);
                for p in marks{
                    let xy=project(pos,look,p);
                    assert!(xy[0].abs()<0.85&&xy[1].abs()<0.85,"{i} {p:?} {xy:?}");
                }
                for p in sky{
                    let xy=project(pos,look,p);
                    assert!(xy[0].abs()<0.90&&xy[1].abs()<0.90,"sky {i} {p:?} {xy:?}");
                }
                let l=project(pos,look,marks[0]);let r=project(pos,look,marks[1]);
                // Stage remains at least 32% of frame width; it is still
                // the hero instead of disappearing into a distant skyline.
                assert!((r[0]-l[0])*0.5>0.32);
            }
        }
    }
    #[test] fn first_panorama_still_clipped_the_celestial_silhouette(){
        assert!(project([18.0,54.0,116.0],[0.0,14.0,-22.0],[0.0,156.0,-175.0])[1]>1.0);
    }
    #[test] fn previous_framing_clipped_venue_edges(){
        let pos=[26.0,40.0,72.0];let look=[0.0,12.0,-30.0];
        assert!(project(pos,look,[107.0,27.0,-54.0])[0]>1.0);
        assert!(project(pos,look,[-56.0,5.0,30.0])[0]< -1.0);
        assert!(project(pos,look,[48.0,0.0,29.0])[1]< -1.0);
    }
}
