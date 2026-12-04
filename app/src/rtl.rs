//! GPUI (Windows, this commit) draws Arabic in logical order left-to-right: letters and words come out reversed.
//! `tx` converts a logical string to a *visual* one: UAX#9 reordering (unicode-bidi) + our own Arabic joining
//! (presentation forms), so the text is already correct when GPUI draws it left-to-right.
//! Set env COUP_BIDI=off to bypass it (to compare).
use crate::arabic_forms::FORMS;
use gpui::SharedString;
use unicode_bidi::{BidiInfo, Level};

const LIGS: [(char, char, char); 4] = [('\u{0622}', '\u{FEF5}', '\u{FEF6}'), ('\u{0623}', '\u{FEF7}', '\u{FEF8}'), ('\u{0625}', '\u{FEF9}', '\u{FEFA}'), ('\u{0627}', '\u{FEFB}', '\u{FEFC}')];

fn forms(c: char) -> Option<&'static (char, char, char, char, char)> {
    FORMS.binary_search_by_key(&c, |f| f.0).ok().map(|i| &FORMS[i])
}
fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7 | 0x06E8 | 0x06EA..=0x06ED)
}
fn is_arabic(c: char) -> bool { matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F) }
fn mirror(c: char) -> char {
    match c { '(' => ')', ')' => '(', '[' => ']', ']' => '[', '{' => '}', '}' => '{', '<' => '>', '>' => '<', _ => c }
}

/// base + its combining marks stay together.
fn clusters(chars: &[char]) -> Vec<Vec<char>> {
    let mut v: Vec<Vec<char>> = Vec::new();
    for &c in chars {
        match v.last_mut() { Some(last) if is_mark(c) => last.push(c), _ => v.push(vec![c]) }
    }
    v
}

fn shape(cl: &[Vec<char>]) -> Vec<Vec<char>> {
    let n = cl.len();
    let mut out = Vec::with_capacity(n);
    let (mut i, mut prev_fwd) = (0, false);
    while i < n {
        let c = cl[i][0];
        if c == '\u{0644}' && i + 1 < n {
            if let Some(l) = LIGS.iter().find(|l| l.0 == cl[i + 1][0]) {
                let mut g = vec![if prev_fwd { l.2 } else { l.1 }];
                g.extend_from_slice(&cl[i][1..]);
                g.extend_from_slice(&cl[i + 1][1..]);
                out.push(g);
                prev_fwd = false;
                i += 2;
                continue;
            }
        }
        let next_back = i + 1 < n && forms(cl[i + 1][0]).map_or(false, |f| f.2 != '\0');
        let (glyph, joins_next) = match forms(c) {
            None => (c, false),
            Some(f) => {
                let jp = prev_fwd && f.2 != '\0';
                let jn = f.3 != '\0' && next_back;
                let pick = match (jp, jn) { (true, true) => f.4, (true, false) => f.2, (false, true) => f.3, (false, false) => f.1 };
                (if pick == '\0' { c } else { pick }, jn)
            }
        };
        let mut g = vec![glyph];
        g.extend_from_slice(&cl[i][1..]);
        out.push(g);
        prev_fwd = joins_next;
        i += 1;
    }
    out
}

pub fn tx(s: &str) -> SharedString {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let off = *OFF.get_or_init(|| std::env::var("COUP_BIDI").map_or(false, |v| v == "off"));
    if off || !s.chars().any(is_arabic) { return SharedString::from(s.to_string()); }
    let info = BidiInfo::new(s, Some(Level::rtl()));
    let mut out = String::with_capacity(s.len() + 8);
    for para in &info.paragraphs {
        let (levels, runs) = info.visual_runs(para, para.range.clone());
        for run in runs {
            let text = &s[run.clone()];
            if levels[run.start].is_rtl() {
                let chars: Vec<char> = text.chars().collect();
                for cluster in shape(&clusters(&chars)).into_iter().rev() {
                    for ch in cluster { out.push(mirror(ch)); }
                }
            } else {
                out.push_str(text);
            }
        }
    }
    SharedString::from(out)
}
