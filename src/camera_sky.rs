//! Editorial priority for visible sky events. It moves the one existing
//! camera only; no extra camera render, geometry, new mode or playback state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action { Normal, RevealWide, HoldWide }

#[derive(Clone, Copy)]
pub(super) struct Cue {
    pub active:bool,
    pub automatic:bool,
    pub protected_view:bool,
    pub suspended:bool,
    pub drone_feature:bool,
    pub already_wide:bool,
}

#[derive(Default)]
pub(super) struct Editor {
    seen_active:bool,
    owns_wide:bool,
}
impl Editor {
    pub fn update(&mut self,c:Cue)->Action {
        if !c.active {
            self.seen_active=false;
            self.owns_wide=false;
            return Action::Normal;
        }
        let opening=!self.seen_active;
        self.seen_active=true;
        // The human's selected angle, a complete FPV flight, a crane
        // reveal and suspended music all outrank an automatic sky edit.
        // Don't chase an event late when a protected shot subsequently ends.
        if !c.automatic||c.protected_view||c.suspended||(c.drone_feature&&!c.already_wide) {
            self.owns_wide=false;
            return Action::Normal;
        }
        if opening {
            self.owns_wide=true;
            if c.already_wide {Action::HoldWide} else {Action::RevealWide}
        } else if self.owns_wide {
            Action::HoldWide
        } else {
            Action::Normal
        }
    }
}

#[cfg(test)]
mod tests {
 use super::*;
 fn cue()->Cue{Cue{active:true,automatic:true,protected_view:false,suspended:false,drone_feature:false,already_wide:false}}
 #[test] fn one_reveal_then_hold_for_full_sky_chapter(){
   let mut e=Editor::default();assert_eq!(e.update(cue()),Action::RevealWide);
   for _ in 0..400{assert_eq!(e.update(Cue{already_wide:true,..cue()}),Action::HoldWide);}
   assert_eq!(e.update(Cue{active:false,..cue()}),Action::Normal);
   assert_eq!(e.update(cue()),Action::RevealWide);
 }
 #[test] fn already_wide_does_not_recut_or_teleport(){
   let mut e=Editor::default();assert_eq!(e.update(Cue{already_wide:true,..cue()}),Action::HoldWide);
 }
 #[test] fn manual_and_fpv_are_never_hijacked(){
   for blocked in [Cue{automatic:false,..cue()},Cue{protected_view:true,..cue()}]{
     let mut e=Editor::default();assert_eq!(e.update(blocked),Action::Normal);
     assert_eq!(e.update(cue()),Action::Normal,"do not snatch the camera later");
   }
 }
 #[test] fn user_override_releases_owned_shot_immediately(){
   let mut e=Editor::default();assert_eq!(e.update(cue()),Action::RevealWide);
   assert_eq!(e.update(Cue{automatic:false,..cue()}),Action::Normal);
   assert_eq!(e.update(cue()),Action::Normal);
 }
 #[test] fn false_drop_or_resume_releases_instead_of_replaying(){
   let mut e=Editor::default();assert_eq!(e.update(cue()),Action::RevealWide);
   assert_eq!(e.update(Cue{suspended:true,..cue()}),Action::Normal);
   assert_eq!(e.update(cue()),Action::Normal);
   assert_eq!(e.update(Cue{active:false,..cue()}),Action::Normal);
   assert_eq!(e.update(cue()),Action::RevealWide);
 }
 #[test] fn dedicated_drone_editor_retains_its_angle(){
   let mut e=Editor::default();assert_eq!(e.update(Cue{drone_feature:true,..cue()}),Action::Normal);
   let mut both=Editor::default();
   assert_eq!(both.update(Cue{drone_feature:true,already_wide:true,..cue()}),Action::HoldWide);
 }
}
