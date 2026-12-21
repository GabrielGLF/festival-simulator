//! Bounded gift acknowledgments on the real stage LED matrix.
const WIDTH: usize = 128;
const HEIGHT: usize = 40;
const BODY_LIMIT: usize = 18;
const GIFT_SECONDS: f32 = 4.2;
const COMMENT_SECONDS: f32 = 3.5;
const COMMENT_LIMIT: usize = 24;
const INTRO_SECONDS: f32 = 0.24;
const ART_GAP_SECONDS: f32 = 4.0;
const MAX_PENDING_AGE: f32 = 36.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Handle {
    bytes: [u8; BODY_LIMIT + 1],
    len: usize,
}

impl Handle {
    fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        let body = raw.strip_prefix('@')?;
        if body.is_empty() || body.len() > BODY_LIMIT * 2 || !body.bytes().all(
            |b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'),
        ) {
            return None;
        }
        let mut bytes = [0; BODY_LIMIT + 1];
        bytes[0] = b'@';
        let len = 1 + body.len().min(BODY_LIMIT);
        for (dst, b) in bytes[1..len].iter_mut().zip(body.bytes()) {
            *dst = b.to_ascii_uppercase();
        }
        Some(Self { bytes, len })
    }

    fn bytes(&self) -> &[u8] { &self.bytes[..self.len] }
}

#[derive(Clone, Copy)]
struct Comment {
    bytes: [u8; COMMENT_LIMIT],
    len: usize,
}
impl Comment {
    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() || text.len() > COMMENT_LIMIT || !text.bytes().all(|b| {
            b.is_ascii_uppercase() || b.is_ascii_digit() || matches!(b, b' ' | b'.' | b'!' | b'?')
        }) {
            return None;
        }
        let mut bytes = [0; COMMENT_LIMIT];
        bytes[..text.len()].copy_from_slice(text.as_bytes());
        Some(Self { bytes, len: text.len() })
    }

    fn lines(&self) -> (&[u8], &[u8]) {
        const LIMIT: usize = 18;
        let text = &self.bytes[..self.len];
        if self.len <= LIMIT { return (text, &[]); }
        // Prefer a space toward the middle; otherwise split a long word.
        if let Some(split) = (6..=LIMIT).rev().find(|&i| text.get(i) == Some(&b' ')) {
            return (&text[..split], &text[split + 1..]);
        }
        (&text[..LIMIT], &text[LIMIT..])
    }
}

#[derive(Clone, Copy)]
enum Card {
    Gift(Handle),
    Comment(Handle, Comment),
}
impl Card {
    fn parse(raw: &str) -> Option<Self> {
        if let Some(row) = raw.strip_prefix("C|") {
            let (handle, text) = row.split_once('|')?;
            Some(Self::Comment(Handle::parse(handle)?, Comment::parse(text)?))
        } else {
            Handle::parse(raw).map(Self::Gift)
        }
    }

    fn is_gift(self) -> bool { matches!(self, Self::Gift(_)) }

    fn handle(self) -> Handle {
        match self { Self::Gift(h) | Self::Comment(h, _) => h }
    }
}
#[derive(Clone, Copy)]
struct Pending { card: Card, received_at: f32 }
#[derive(Clone, Copy)]
struct Active { card: Card, started_at: f32, intro: bool }

#[derive(Default)]
pub(crate) struct GiftScreen {
    pending: Option<Pending>,
    active: Option<Active>,
    next_poll: f32,
    next_show: f32,
    preview: bool,
}

impl GiftScreen {
    /// Returns true only when the texture needs to switch modes.
    pub(crate) fn update(&mut self, now: f32, music_protected: bool, silence: bool) -> bool {
        let input = if now >= self.next_poll {
            self.next_poll = now + 0.15;
            self.preview = silence && preview_active();
            read_gift()
        } else { String::new() };
        let was_visible = self.visible();
        let changed = self.tick(now, music_protected || (silence && !self.preview), &input);
        if changed {
            if !was_visible {
                if let Some(active) = self.active {
                    let handle = active.card.handle();
                    let name = std::str::from_utf8(handle.bytes()).unwrap_or_default();
                    let tag = if active.card.is_gift() { "shown" } else { "shown-comment" };
                    report_state(&format!("{tag}:{name}"));
                }
            } else if !self.visible() {
                report_state("idle");
            }
        }
        changed
    }

    fn tick(&mut self, now: f32, protected: bool, input: &str) -> bool {
        if self.pending.is_some_and(|p| now - p.received_at > MAX_PENDING_AGE) {
            self.pending = None;
        }
        if let Some(card) = Card::parse(input) {
            let keep_gift = self.pending.is_some_and(|p| p.card.is_gift()) && !card.is_gift();
            if !keep_gift { self.pending = Some(Pending { card, received_at: now }); }
        }
        if let Some(active) = self.active.as_mut() {
            let age = now - active.started_at;
            let duration = if active.card.is_gift() { GIFT_SECONDS } else { COMMENT_SECONDS };
            if protected || age >= duration {
                self.active = None;
                self.next_show = now + ART_GAP_SECONDS;
                return true;
            }
            if active.intro && age >= INTRO_SECONDS {
                active.intro = false;
                return true;
            }
        } else if !protected && now >= self.next_show {
            if let Some(p) = self.pending.take() {
                self.active = Some(Active { card: p.card, started_at: now, intro: true });
                return true;
            }
        }
        false
    }

    pub(crate) fn visible(&self) -> bool { self.active.is_some() }

    pub(crate) fn draw(
        &self,
        grid: &mut Vec<[f32; 3]>,
        glyph: impl Fn(char) -> [&'static str; 7],
    ) {
        let Some(active) = self.active else { return; };
        match active.card {
            Card::Gift(handle) => draw_card(grid, handle, active.intro, glyph),
            Card::Comment(handle, comment) => draw_comment(grid, handle, comment, active.intro, glyph),
        }
    }
}

fn draw_type(
    grid: &mut [[f32; 3]], text: &[u8], top: usize, sx: usize, sy: usize,
    rgb: [f32; 3], glyph: &impl Fn(char) -> [&'static str; 7],
) {
    let text_width = (text.len() * 6 - 1) * sx;
    let left = WIDTH.saturating_sub(text_width) / 2;
    for (i, b) in text.iter().enumerate() {
        let mark = match b {
            b'@' => [".###.","#...#","#.###","#.#.#","#.###","#....",".####"],
            b'_' => [".....",".....",".....",".....",".....",".....","#####"],
            &b => glyph(char::from(b)),
        };
        for (row, mask) in mark.iter().enumerate() {
            for (col, dot) in mask.bytes().enumerate() {
                if dot != b'#' { continue; }
                for dy in 0..sy {
                    for dx in 0..sx {
                        let x = left + (i * 6 + col) * sx + dx;
                        let y = top + row * sy + dy;
                        if x < WIDTH && y < HEIGHT { grid[y * WIDTH + x] = rgb; }
                    }
                }
            }
        }
    }
}

fn draw_card(
    grid: &mut Vec<[f32; 3]>, handle: Handle, intro: bool,
    glyph: impl Fn(char) -> [&'static str; 7],
) {
    grid.resize(WIDTH * HEIGHT, [0.0; 3]);
    let line = if intro { [0.98, 0.63, 0.21] } else { [0.64, 0.39, 0.13] };
    let title = [0.76, 0.49, 0.24];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let sx = x.min(WIDTH - 1 - x);
            let sy = y.min(HEIGHT - 1 - y);
            let corner_bracket = (sx == 2 && (3..11).contains(&sy))
                || (sy == 2 && (3..19).contains(&sx));
            let line_accent = (y == 11 || y == 32) && (16..112).contains(&x);
            let side_stripe = (x % 4 == 0) && (sx < 7) && (12..28).contains(&y);
            grid[y * WIDTH + x] = if corner_bracket {
                line
            } else if line_accent {
                [0.26, 0.18, 0.083]
            } else if side_stripe {
                [0.10, 0.30, 0.32]
            } else {
                let v = if y % 2 == 0 { 0.012 } else { 0.015 };
                [v, v * 1.72, v * 2.5]
            };
        }
    }
    let name = handle.bytes();
    let xs = if name.len() <= 9 { 2 } else { 1 };
    draw_type(grid, b"VALEU PELO PRESENTE", 4, 1, 1, title, &glyph);
    draw_type(grid, name, 15, xs, 2, [1.0, 0.91, 0.74], &glyph);
    // Short bright underbars support the lead-in without full-screen white.
    for x in 46..82 {
        if x < 60 || x >= 68 { grid[35 * WIDTH + x] = line; }
    }
}

fn draw_comment(
    grid: &mut Vec<[f32; 3]>, handle: Handle, comment: Comment, intro: bool,
    glyph: impl Fn(char) -> [&'static str; 7],
) {
    grid.resize(WIDTH * HEIGHT, [0.0; 3]);
    let line = if intro { [0.14, 0.82, 0.86] } else { [0.09, 0.46, 0.51] };
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let sx = x.min(WIDTH - 1 - x);
            let sy = y.min(HEIGHT - 1 - y);
            let bracket = (sx == 2 && (3..10).contains(&sy))
                || (sy == 2 && (3..13).contains(&sx));
            let strip = (y == 11 || y == 28) && (14..114).contains(&x);
            grid[y * WIDTH + x] = if bracket { line } else if strip {
                [0.034, 0.16, 0.21]
            } else {
                let v = if y % 2 == 0 { 0.014 } else { 0.018 };
                [v, v * 1.5, v * 2.6]
            };
        }
    }
    let (line_a, line_b) = comment.lines();
    draw_type(grid, b"NO CHAT", 3, 1, 1, [0.22, 0.63, 0.71], &glyph);
    let rgb = [0.81, 0.96, 1.0];
    if line_b.is_empty() {
        draw_type(grid, line_a, 13, if line_a.len() <= 9 { 2 } else { 1 }, 2, rgb, &glyph);
    } else {
        draw_type(grid, line_a, 12, 1, 1, rgb, &glyph);
        draw_type(grid, line_b, 20, 1, 1, rgb, &glyph);
    }
    draw_type(grid, handle.bytes(), 30, 1, 1, [0.34, 0.69, 0.76], &glyph);
}


#[cfg(target_arch = "wasm32")]
mod browser {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(catch, js_namespace = window, js_name = __festivalTikTokGiftScreenNext)]
        pub(super) fn next_gift() -> Result<String, JsValue>;
        #[wasm_bindgen(catch, js_namespace = window, js_name = __festivalTikTokGiftPreviewActive)]
        pub(super) fn preview_active() -> Result<bool, JsValue>;
        #[wasm_bindgen(catch, js_namespace = window, js_name = __festivalTikTokGiftScreenState)]
        pub(super) fn state(state: &str) -> Result<(), JsValue>;
    }
}
#[cfg(target_arch = "wasm32")]
fn read_gift() -> String { browser::next_gift().unwrap_or_default() }
#[cfg(not(target_arch = "wasm32"))]
fn read_gift() -> String { String::new() }

#[cfg(target_arch = "wasm32")]
fn preview_active() -> bool { browser::preview_active().unwrap_or(false) }
#[cfg(not(target_arch = "wasm32"))]
fn preview_active() -> bool { false }

fn report_state(state: &str) {
    #[cfg(target_arch = "wasm32")]
    let _ = browser::state(state);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = state;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_bounds_handles_without_allowing_arbitrary_text() {
        assert_eq!(Handle::parse(" @someone_123 ").unwrap().bytes(), b"@SOMEONE_123");
        assert_eq!(Handle::parse("@abcde12345fghij67890").unwrap().bytes(), b"@ABCDE12345FGHIJ678");
        for invalid in ["", "@", "test", "@with space", "@maria<lol>", "@ação", "@multi@wrong"] {
            assert!(Handle::parse(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn defers_to_drop_and_coalesces_pending_gifts() {
        let mut screen = GiftScreen::default();
        assert!(!screen.tick(0.0, true, "@first"));
        assert!(!screen.tick(1.0, true, "@latest"));
        assert!(screen.tick(2.0, false, ""));
        assert_eq!(screen.active.unwrap().card.handle().bytes(), b"@LATEST");
        assert!(screen.tick(2.25, false, ""));
        assert!(!screen.tick(2.6, false, "@next"));
        assert!(screen.tick(2.7, true, ""), "actual drop restores stage visuals");
        assert!(!screen.visible());
        assert!(!screen.tick(6.6, false, ""), "music gets its gap");
        assert!(screen.tick(6.8, false, ""));
        assert!(screen.tick(11.1, false, ""), "gift finishes");
        assert!(!screen.visible());
    }

    #[test]
    fn screen_grid_stays_dark_except_for_typography_and_trim() {
        let mut grid = Vec::new();
        draw_card(&mut grid, Handle::parse("@aaaaaaaaaaaaaaaaaa").unwrap(),
                  true, |_| ["#####"; 7]);
        assert_eq!(grid.len(), WIDTH * HEIGHT);
        assert!(grid.iter().filter(|rgb| rgb[0] > 0.65).count() < grid.len() / 2);
        assert!(grid[15 * WIDTH + 118][0] > 0.9, "long safe handle remains on the panel");
        assert!(grid[40][0] < 0.032);
    }

    #[test]
    fn stale_gifts_do_not_pop_in_after_a_long_drop() {
        let mut screen = GiftScreen::default();
        assert!(!screen.tick(1.0, true, "@earlier"));
        assert!(!screen.tick(41.0, false, ""));
        assert!(!screen.visible());
    }

    #[test]
    fn moderated_comments_have_their_own_validation_and_split() {
        let Some(Card::Comment(handle, c)) = Card::parse("C|@mix|QUE SET INSANO! TESTE 12") else { panic!() };
        assert_eq!(handle.bytes(), b"@MIX");
        assert_eq!(c.lines(), (b"QUE SET INSANO!".as_slice(), b"TESTE 12".as_slice()));
        for bad in ["C|@mix|texto", "C|@mix|HTML<L>", "C|@mix|OK|PLUS",
                    "C|@mix|ABCDEFGHIJKLMNOPQRSTUVWXYZ", "C|mix|OK"] {
            assert!(Card::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn pending_gift_cannot_be_replaced_by_comment() {
        let mut screen = GiftScreen::default();
        assert!(!screen.tick(0.0, true, "@gift"));
        assert!(!screen.tick(1.0, true, "C|@mix|FICOU INSANO!"));
        assert!(screen.tick(2.0, false, ""));
        assert!(screen.active.unwrap().card.is_gift());
    }

}
