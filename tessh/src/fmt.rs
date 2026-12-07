//! `tessh --fmt`: tessh laid out one way. It only changes what can't change
//! what the code means: indentation (2 spaces a level), runs of spaces
//! between words, trailing whitespace and blank lines. Strings, heredoc
//! bodies, comments (and the room before an end-of-line one), and whether an
//! `=` is spaced or glued (two different things in tessh) are left as they
//! are. The result is read again and must give the same forms as before, or
//! nothing is changed.

use crate::forms::show;
use crate::reader::{heredoc_tokens, read_at};

/// The width of a level of indentation.
const INDENT: usize = 2;

/// The formatted text, or why it isn't (it doesn't read, or formatting it
/// would change what it says, which is a bug here).
pub fn format(text: &str) -> Result<String, String> {
    let before = read_at(text, 1).map_err(|e| format!("{}:{}: {}", e.line, e.col + 1, e.msg))?;
    let out = layout(text);
    let after = read_at(&out, 1).map_err(|e| format!("formatting would break it ({}:{}: {}), so it's left as it is", e.line, e.col + 1, e.msg))?;
    let a: Vec<String> = before.iter().map(show).collect();
    let b: Vec<String> = after.iter().map(show).collect();
    if a != b {
        let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
        let line = before.get(i).and_then(|f| f.pos).map(|p| p.line).unwrap_or(1);
        if std::env::var_os("TESSH_FMT_DEBUG").is_some() {
            eprintln!("--- was\n{}\n--- would be\n{}", a.get(i).map(String::as_str).unwrap_or(""), b.get(i).map(String::as_str).unwrap_or(""));
        }
        return Err(format!("{line}: formatting would change what this says, so the file is left as it is (a bug in tessh --fmt)"));
    }
    Ok(out)
}

/// What a line starts inside of.
#[derive(Clone, Copy, PartialEq)]
enum Within {
    Nothing,
    /// A string from a line before: (quote byte, triple).
    Str(u8, bool),
}

fn layout(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<String> = vec![];
    let mut within = Within::Nothing;
    let mut depth: i32 = 0;
    // (A line that goes on from the one before: \, |, && or || at its end.)
    let mut cont = false;
    // (Heredocs a line started: their end words, in order; the one being read.)
    let mut pending: Vec<(String, bool)> = vec![];
    let mut heredoc: Option<(String, bool)> = None;
    // (Indentation: the widths of the open levels; how much the last line
    // that began a statement moved, for the lines that go on from it.)
    let mut stack: Vec<usize> = vec![0];
    let mut shift: isize = 0;
    let mut blanks = 0;
    let mut last_level = 0;
    let mut stmt_indent = 0;
    for (n, raw) in lines.iter().enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some((delim, strip)) = &heredoc {
            let body = if *strip { line.trim_start_matches('\t') } else { line };
            let done = body == delim;
            out.push(line.to_string());
            if done {
                heredoc = if pending.is_empty() { None } else { Some(pending.remove(0)) };
            }
            continue;
        }
        if let Within::Str(..) = within {
            // (Inside a string: as it is, though where it ends is scanned.)
            let (rest, w, d, c) = scan(line, within, depth);
            let _ = rest;
            out.push(line.to_string());
            within = w;
            depth = d;
            cont = c;
            continue;
        }
        let trimmed = line.trim_start_matches(' ');
        if trimmed.trim().is_empty() {
            blanks += 1;
            continue;
        }
        let width = line.len() - trimmed.len();
        let free = depth == 0 && !cont;
        let is_comment = trimmed.starts_with('#') && !trimmed.starts_with("#_");
        let indent = if n == 0 && trimmed.starts_with("#!") {
            0
        } else if free {
            let level = if is_comment {
                // (A comment at a level — an open one, or the next code
                // line's — moves with it; one anywhere else is lined up
                // with something on purpose, and stays where it is.)
                let next = lines[n + 1..].iter().map(|l| l.strip_suffix('\r').unwrap_or(l)).find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).map(|l| l.len() - l.trim_start_matches(' ').len());
                if let Some(k) = stack.iter().position(|&w| w == width) {
                    Some(k)
                } else if next == Some(width) && width > *stack.last().unwrap() {
                    Some(stack.len())
                } else {
                    None
                }
            } else {
                while stack.len() > 1 && width < *stack.last().unwrap() {
                    stack.pop();
                }
                if width > *stack.last().unwrap() {
                    stack.push(width);
                }
                Some(stack.len() - 1)
            };
            let new = level.map(|l| l * INDENT).unwrap_or(width);
            if let (false, Some(level)) = (is_comment, level) {
                shift = new as isize - width as isize;
                last_level = level;
                stmt_indent = new;
            }
            new
        } else if depth == 0 && cont {
            // (A pipe's next stage, or after a \: a level in.)
            stmt_indent + INDENT
        } else {
            // (Inside brackets: as it was, moved with its first line.)
            (width as isize + shift).max(0) as usize
        };
        // (Blank lines: two at most at the top level, one in a block, none
        // at the start.)
        if !out.is_empty() && blanks > 0 {
            let most = if free && last_level == 0 && indent == 0 { 2 } else { 1 };
            for _ in 0..blanks.min(most) {
                out.push(String::new());
            }
        }
        blanks = 0;
        let (body, w, d, c) = scan(trimmed, Within::Nothing, depth);
        for (_, _, _, strip, _, delim) in heredoc_tokens(trimmed) {
            pending.push((delim, strip));
        }
        out.push(format!("{}{}", " ".repeat(indent), body));
        within = w;
        depth = d;
        cont = c;
        if heredoc.is_none() && !pending.is_empty() {
            heredoc = Some(pending.remove(0));
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// One line's text after its indentation, laid out: runs of spaces outside
/// strings made one (but before a comment), the end's whitespace trimmed
/// (but inside a string). Returns it, what the next line starts inside of,
/// the bracket depth after it, and whether the next line goes on from it.
fn scan(line: &str, start: Within, depth0: i32) -> (String, Within, i32, bool) {
    let b = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    let mut within = start;
    let mut depth = depth0;
    let mut comment_at: Option<usize> = None;
    while i < b.len() {
        let c = b[i];
        if let Within::Str(q, triple) = within {
            if c == b'\\' && q == b'"' && i + 1 < b.len() {
                out.push_str(&line[i..i + 2]);
                i += 2;
                continue;
            }
            if c == q && (!triple || line[i..].starts_with(if q == b'"' { "\"\"\"" } else { "'''" })) {
                let n = if triple { 3 } else { 1 };
                out.push_str(&line[i..i + n]);
                i += n;
                within = Within::Nothing;
                continue;
            }
            let ch = line[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        match c {
            b'#' if (i == 0 || b" \t([{".contains(&b[i - 1])) && !(b.get(i + 1) == Some(&b'_') && b.get(i + 2) != Some(&b'_')) => {
                comment_at = Some(out.len());
                out.push_str(line[i..].trim_end());
                i = b.len();
                continue;
            }
            b'\\' if i + 1 < b.len() => {
                let ch = line[i + 1..].chars().next().unwrap();
                out.push('\\');
                out.push(ch);
                i += 1 + ch.len_utf8();
                continue;
            }
            b'"' | b'\'' => {
                let triple = line[i..].starts_with(if c == b'"' { "\"\"\"" } else { "'''" });
                let n = if triple { 3 } else { 1 };
                out.push_str(&line[i..i + n]);
                i += n;
                within = Within::Str(c, triple);
                continue;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = (depth - 1).max(0),
            b' ' | b'\t' => {
                let mut j = i;
                while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
                    j += 1;
                }
                // (Before an end-of-line comment: the room kept, its
                // alignment someone's choice. At the end: nothing.)
                let comment_next = j < b.len() && b[j] == b'#';
                if j >= b.len() {
                } else if comment_next {
                    out.push_str(&line[i..j]);
                } else {
                    out.push(' ');
                }
                i = j;
                continue;
            }
            _ => {}
        }
        let ch = line[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    // (A string not closed by the line's end goes on to the next, one-quote
    // ones too: the lines inside it are left as they are.)
    let code = match comment_at {
        Some(k) => out[..k].trim_end().to_string(),
        None => out.clone(),
    };
    let cont = within == Within::Nothing && (code.ends_with('\\') || [" |", " ||", " &&"].iter().any(|e| code.ends_with(e)) && !code.ends_with("||||"));
    (out, within, depth, cont)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lays_out_without_changing_meaning() {
        let src = "#!/usr/bin/env tessh\n\n\n\nx    =   1   \ndef f [a   b]\n    if $a\n          print   \"a   b\"   # keep   this\n    else\n          print b\n\n\n\nenv=1 cmd   x=2\ncat <<END\n   keep   this   \nEND\ns = '''\n  inside    \n'''\nls |\n      grep x\n";
        let want = "#!/usr/bin/env tessh\n\n\nx = 1\ndef f [a b]\n  if $a\n    print \"a   b\"   # keep   this\n  else\n    print b\n\n\nenv=1 cmd x=2\ncat <<END\n   keep   this   \nEND\ns = '''\n  inside    \n'''\nls |\n  grep x\n";
        let got = format(src).unwrap();
        assert_eq!(got, want);
        assert_eq!(format(&got).unwrap(), got, "formatting is stable");
    }
}
