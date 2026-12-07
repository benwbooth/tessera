//! Drawing the editor inline, at the bottom like a shell prompt: its rows
//! are [top, top + height) on the screen; more lines grow it downward (the
//! screen scrolls when it reaches the bottom, as any prompt's would).
//!
//! A popup (completion, a list, a tooltip, help) never moves the editor: it
//! goes under it when the screen has the room there, else over it, drawn on
//! top of the output above. When it goes, the cells it covered are blanked
//! (what the output had there can't be asked of the terminal), the rest of
//! those lines left as they were. Only rows that changed are written.

use super::{Col, Hit, Line, Sty};
use std::io::Write;
use unicode_width::UnicodeWidthStr;

pub struct Overlay {
    pub lines: Vec<Line>,
    /// Its left column.
    pub col: usize,
    /// The cursor in it (a search field, vi's : line), (row, column).
    pub cursor: Option<(usize, usize)>,
}

pub struct Frame {
    pub rows: Vec<Line>,
    /// The cursor: (row, column) in rows; None hides it.
    pub cursor: Option<(usize, usize)>,
    /// Paint the rows' empty ends with this (the editor's panel tint).
    pub fill: Option<Col>,
    pub overlay: Option<Overlay>,
    /// The first rows that aren't the editor's panel (the ls listing):
    /// not painted with `fill`.
    pub bare: usize,
}

pub struct Screen {
    pub top: u16,
    height: u16,
    last: Vec<String>,
    hits: Vec<Vec<Hit>>,
    /// The popup as drawn: (screen row, column, width, encoded) per row.
    pop: Vec<(u16, usize, usize, String)>,
    pop_hits: Vec<(u16, Vec<Hit>)>,
    cols: u16,
    rows: u16,
    /// Where the cursor was left (None: hidden), so an unchanged frame
    /// writes nothing at all.
    cursor_at: Option<(u16, u16)>,
}

pub fn sgr(s: &Sty) -> String {
    let mut p: Vec<String> = vec!["0".into()];
    let col = |c: Col, fg: bool| match c {
        Col::Ansi(n) if n < 8 => format!("{}", if fg { 30 } else { 40 } + n as u32),
        Col::Ansi(n) => format!("{}", if fg { 90 } else { 100 } + (n as u32 & 7)),
        Col::Rgb(r, g, b) => format!("{};2;{r};{g};{b}", if fg { 38 } else { 48 }),
    };
    if s.bold {
        p.push("1".into());
    }
    if s.dim {
        p.push("2".into());
    }
    if s.italic {
        p.push("3".into());
    }
    if let Some(c) = s.curl {
        p.push("4:3".into());
        p.push(match c {
            Col::Ansi(n) => format!("58;5;{n}"),
            Col::Rgb(r, g, b) => format!("58;2;{r};{g};{b}"),
        });
    } else if s.underline {
        p.push("4".into());
    }
    if let Some(c) = s.fg {
        p.push(col(c, true));
    }
    if let Some(c) = s.bg {
        p.push(col(c, false));
    }
    format!("\x1b[{}m", p.join(";"))
}

/// A line as the terminal gets it, cut to `cols` columns; each column's
/// meaning for the mouse; and the width used.
fn encode(l: &Line, cols: usize) -> (String, Vec<Hit>, usize) {
    let mut out = String::new();
    let mut hits = Vec::with_capacity(cols);
    let mut w = 0;
    for s in l {
        if w >= cols {
            break;
        }
        let mut piece = String::new();
        for ch in s.text.chars() {
            // (A control character takes no column, and so shows nothing: a
            // space for it made the row a column wider than it was laid out.)
            let Some(cw) = unicode_width::UnicodeWidthChar::width(ch) else { continue };
            if w + cw > cols {
                break;
            }
            piece.push(ch);
            for _ in 0..cw {
                hits.push(s.hit.clone());
            }
            w += cw;
        }
        out.push_str(&sgr(&s.sty));
        out.push_str(&piece);
    }
    (out, hits, w)
}

/// A whole row: the rest of it cleared (or the panel's color).
fn encode_row(l: &Line, cols: usize, fill: Option<Col>) -> (String, Vec<Hit>) {
    let (mut out, mut hits, _) = encode(l, cols);
    match fill {
        Some(c) => out.push_str(&sgr(&Sty { bg: Some(c), ..Default::default() })),
        None => out.push_str("\x1b[0m"),
    }
    out.push_str("\x1b[K\x1b[0m");
    hits.resize(cols, Hit::None);
    (out, hits)
}

impl Screen {
    pub fn new() -> Screen {
        Screen { top: 0, height: 0, last: vec![], hits: vec![], pop: vec![], pop_hits: vec![], cols: 80, rows: 24, cursor_at: None }
    }

    /// Start a new prompt at the cursor's row. One position query, and
    /// only when the terminal answers (`answers`: a bare PTY never does, and
    /// crossterm waits 2 s for it); keys typed meanwhile stay queued in
    /// crossterm's reader for the editor, as typed. (Reading stdin here
    /// instead and decoding the bytes by hand turned kitty-protocol keys and
    /// focus reports into junk in the line: `ls` came out `Ols`.)
    pub fn begin(&mut self, answers: bool) {
        let (c, r) = super::term::Term::size();
        self.cols = c;
        self.rows = r;
        let pos = if answers { crossterm::cursor::position().ok() } else { None };
        // (Not at a line's start, as after output with no newline: a new line first.)
        if pos.is_some_and(|(x, _)| x > 0) {
            print!("\r\n");
        }
        // (No answer: the prompt draws where the last one was.)
        self.top = pos.map(|(_, y)| y).unwrap_or(self.top);
        self.height = 0;
        self.last.clear();
        self.hits.clear();
        self.pop.clear();
        self.pop_hits.clear();
    }

    /// The terminal changed size: drawn again from the editor's top.
    pub fn resized(&mut self, cols: u16, rows: u16) {
        self.cols = cols;
        self.rows = rows;
        // (The terminal may have moved the lines when it changed size —
        // reflowed them, scrolled them up as it got shorter, as some do while
        // a full-screen program had it: where the editor is now, from where
        // the cursor is, which was a known row of it.)
        if let (Some((r, _)), Ok((_, now))) = (self.cursor_at.filter(|c| c.0 >= self.top), crossterm::cursor::position()) {
            self.top = now.saturating_sub(r.saturating_sub(self.top));
        }
        self.top = self.top.min(rows.saturating_sub(1));
        let mut o = std::io::stdout();
        // (Marked as the prompt again: a terminal that lost the mark — one
        // reattached from a snapshot — then clears it on the next resize
        // rather than reflowing it into stale copies.)
        let _ = write!(o, "\x1b[{};1H\x1b[J\x1b]133;A;redraw=1\x07", self.top + 1);
        self.last.clear();
        self.pop.clear();
        self.pop_hits.clear();
        self.height = 0;
    }

    pub fn cols(&self) -> usize {
        self.cols as usize
    }
    pub fn rows(&self) -> usize {
        self.rows as usize
    }
    /// Rows free under the editor.
    pub fn below(&self) -> usize {
        self.rows.saturating_sub(self.top + self.height) as usize
    }

    /// Where a popup goes for a frame `h` rows tall whose first `bare` rows
    /// are the ls listing (which it may cover): (its first row, the rows it
    /// gets). Under the editor if `n` rows fit there, else just above the
    /// editor's own rows if they fit there, else the bigger side, cut to it.
    /// Never over the editor: the input always shows.
    fn popup_place(&self, h: usize, bare: usize, n: usize) -> (i32, usize) {
        let rows = self.rows as usize;
        let skip = h.saturating_sub(rows);
        let h = h - skip;
        // (Where the editor will be: moved up when it's taller than the room left.)
        let top = (self.top as usize).min(rows - h);
        let below = rows - (top + h);
        let above = top + bare.saturating_sub(skip);
        if below >= n {
            ((top + h) as i32, n)
        } else if above >= n {
            ((above - n) as i32, n)
        } else if below >= above {
            ((top + h) as i32, below)
        } else {
            (0, above)
        }
    }

    /// The most rows a popup can have beside a frame (see popup_place).
    pub fn popup_room(&self, f: &Frame) -> usize {
        self.popup_place(f.rows.len(), f.bare, usize::MAX).1
    }

    /// What's at a screen cell (the mouse): None when it's not the editor's.
    pub fn hit(&self, col: u16, row: u16) -> Option<&Hit> {
        if let Some((_, h)) = self.pop_hits.iter().find(|(r, _)| *r == row) {
            if let Some(x) = h.get(col as usize).filter(|x| **x != Hit::None) {
                return Some(x);
            }
        }
        if row < self.top {
            return None;
        }
        self.hits.get((row - self.top) as usize).and_then(|r| r.get(col as usize))
    }
    /// Whether a screen cell is in the popup.
    pub fn in_popup(&self, col: u16, row: u16) -> bool {
        self.pop.iter().any(|(r, c, w, _)| *r == row && (col as usize) >= *c && (col as usize) < c + w)
    }

    /// Draw a frame: only the rows that changed, the popup's rows only
    /// where they changed, nothing at all when nothing did (a pointer move
    /// over the same thing). No blank-then-redraw, so nothing flickers.
    pub fn draw(&mut self, f: &Frame) {
        use std::fmt::Write as _;
        let mut b = String::new();
        let cols = self.cols as usize;
        let skip = f.rows.len().saturating_sub(self.rows as usize);
        let rows = &f.rows[skip..];
        let h = rows.len() as u16;
        let old_pop = std::mem::take(&mut self.pop);
        let mut full = false;
        if self.top + h > self.rows {
            // (Taller than the room left: the screen scrolls up, as for any
            // prompt; what was above goes into the scrollback.)
            let over = self.top + h - self.rows;
            for (r, c, w, _) in &old_pop {
                let _ = write!(b, "\x1b[{};{}H\x1b[0m{}", r + 1, c + 1, " ".repeat(*w));
            }
            let _ = write!(b, "\x1b[{};1H{}", self.rows, "\n".repeat(over as usize));
            self.top -= over;
            self.last.clear();
            full = true;
        }
        // The popup as it will be: under the editor if it fits there, else over it.
        let mut new_pop: Vec<(u16, usize, usize, String)> = vec![];
        let mut pop_hits = vec![];
        let mut cursor = f.cursor.filter(|(r, _)| *r >= skip).map(|(r, c)| (self.top + (r - skip) as u16, c));
        if let Some(ov) = &f.overlay {
            // (Over the ls listing's last rows when it's above the editor, not
            // above the listing, which can reach the screen's top. Too tall
            // for either side, which the view avoids by sizing it to the
            // room: cut, keeping its rows nearest the editor.)
            let n = ov.lines.len();
            let (at, fits) = self.popup_place(f.rows.len(), f.bare, n);
            let below = at >= (self.top + h) as i32;
            let first = if below { 0 } else { n - fits };
            let start = at - first as i32;
            for (i, l) in ov.lines.iter().enumerate() {
                let r = start + i as i32;
                if i < first || i >= first + fits || r < 0 || r >= self.rows as i32 {
                    continue;
                }
                let r = r as u16;
                let (s, hm, w) = encode(l, cols.saturating_sub(ov.col));
                let mut row = vec![Hit::None; ov.col];
                row.extend(hm);
                row.resize(cols, Hit::None);
                pop_hits.push((r, row));
                new_pop.push((r, ov.col, w, s));
            }
            if let Some((cr, cc)) = ov.cursor.filter(|c| c.0 >= first && c.0 < first + fits) {
                let r = start + cr as i32;
                if r >= 0 {
                    cursor = Some((r as u16, ov.col + cc));
                }
            }
        }
        // (The old popup's rows outside the editor that the new one doesn't
        // draw the same: blanked.)
        if !full {
            for old in &old_pop {
                let (r, c, w, _) = old;
                if (*r < self.top || *r >= self.top + h) && !new_pop.contains(old) {
                    let _ = write!(b, "\x1b[{};{}H\x1b[0m{}", r + 1, c + 1, " ".repeat(*w));
                }
            }
        }
        let mut hits = Vec::with_capacity(rows.len());
        let mut encoded = Vec::with_capacity(rows.len());
        let mut redrawn: Vec<u16> = vec![];
        for (i, l) in rows.iter().enumerate() {
            let (s, hm) = encode_row(l, cols, if i + skip < f.bare { None } else { f.fill });
            hits.push(hm);
            let r = self.top + i as u16;
            // (A row the old popup covered, and the new doesn't the same way: drawn again.)
            let uncovered = old_pop.iter().any(|o| o.0 == r && !new_pop.contains(o));
            if self.last.get(i) != Some(&s) || uncovered {
                let _ = write!(b, "\x1b[{};1H{}", r + 1, s);
                redrawn.push(r);
            }
            encoded.push(s);
        }
        if h < self.height {
            let _ = write!(b, "\x1b[{};1H\x1b[J", self.top + h + 1);
            redrawn.extend(self.top + h..self.top + self.height);
        }
        self.last = encoded;
        self.hits = hits;
        self.height = h;
        // The popup's rows: those new or changed, or under a row just drawn.
        for p in &new_pop {
            if full || !old_pop.contains(p) || redrawn.contains(&p.0) {
                let _ = write!(b, "\x1b[{};{}H{}\x1b[0m", p.0 + 1, p.1 + 1, p.3);
            }
        }
        self.pop = new_pop;
        self.pop_hits = pop_hits;
        let cursor = cursor.map(|(r, c)| (r, c as u16));
        if b.is_empty() && cursor == self.cursor_at {
            return;
        }
        let mut o = std::io::stdout().lock();
        // (One frame, synchronized output: terminals that know it show it whole.)
        let _ = write!(o, "\x1b[?2026h\x1b[?25l{b}");
        if let Some((r, c)) = cursor {
            let _ = write!(o, "\x1b[{};{}H\x1b[2 q\x1b[?25h", r + 1, c + 1);
        }
        let _ = write!(o, "\x1b[?2026l");
        self.cursor_at = cursor;
        let _ = o.flush();
    }

    /// The editor and its popup off the screen (something's printed there).
    pub fn clear(&mut self) {
        let mut o = std::io::stdout();
        for (r, c, w, _) in std::mem::take(&mut self.pop) {
            let _ = write!(o, "\x1b[{};{}H\x1b[0m{}", r + 1, c + 1, " ".repeat(w));
        }
        let _ = write!(o, "\x1b[{};1H\x1b[J", self.top + 1);
        let _ = o.flush();
        self.pop_hits.clear();
        self.height = 0;
        self.last.clear();
        self.cursor_at = None;
    }

    /// The column a run of the same hit starts at on a row (a button's left edge).
    pub fn run_start(&self, col: u16, row: u16) -> usize {
        let Some(h) = self.hit(col, row).cloned() else { return col as usize };
        let mut c = col;
        while c > 0 && self.hit(c - 1, row) == Some(&h) {
            c -= 1;
        }
        c as usize
    }

    /// Done with this prompt: the final look stays (the prompt and what was
    /// run, as a shell leaves them) and the cursor goes under it.
    pub fn finish(&mut self, f: &Frame) {
        let mut plain = Frame { rows: f.rows.clone(), cursor: None, fill: None, overlay: None, bare: 0 };
        if plain.rows.is_empty() {
            plain.rows.push(vec![]);
        }
        self.last.clear();
        self.draw(&plain);
        let mut o = std::io::stdout();
        if self.top + self.height >= self.rows {
            // (At the bottom: a new line scrolls it up.)
            let _ = write!(o, "\x1b[{};1H\r\n\x1b[?25h", self.rows);
        } else {
            let _ = write!(o, "\x1b[{};1H\x1b[J\x1b[?25h", self.top + self.height + 1);
        }
        let _ = o.flush();
        self.height = 0;
        self.hits.clear();
        self.pop_hits.clear();
    }
}

/// A line as the terminal gets it (printed, not drawn: the ls listing
/// left in the scrollback).
pub fn line_text(l: &Line, cols: usize) -> String {
    format!("{}\x1b[0m", encode(l, cols).0)
}

/// Columns a string takes.
pub fn cols_of(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

#[cfg(test)]
mod popup_tests {
    use super::Screen;

    fn at(top: u16, rows: u16) -> Screen {
        let mut s = Screen::new();
        s.top = top;
        s.rows = rows;
        s
    }

    #[test]
    fn a_popup_never_covers_the_editor() {
        // (12 rows, the editor's 3 at rows 5–7: 5 free above, 4 below.)
        let s = at(5, 12);
        assert_eq!(s.popup_place(3, 0, 4), (8, 4), "fits under it");
        assert_eq!(s.popup_place(3, 0, 5), (0, 5), "fits above it");
        assert_eq!(s.popup_place(3, 0, 9), (0, 5), "too tall: the bigger side, cut");
        assert_eq!(at(3, 12).popup_place(3, 0, 9), (6, 6), "the bigger side is below");
        // (The ls listing's 2 rows above the editor's own: the popup may cover them.)
        assert_eq!(at(5, 12).popup_place(5, 2, 9), (0, 7));
        // (Taller than the screen: the editor fills it, no room either side.)
        assert_eq!(at(5, 4).popup_place(6, 0, 3).1, 0);
    }
}
