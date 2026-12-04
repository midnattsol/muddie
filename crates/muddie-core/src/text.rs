//! Styled text model shared by the core and every frontend.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Color {
    /// The frontend's default foreground or background.
    #[default]
    Default,
    /// xterm 256-colour palette index; 0-15 are the classic ANSI colours.
    Indexed(u8),
    Rgb(u8, u8, u8),
}

impl Color {
    /// The red, green and blue of an index of the 256-colour palette past
    /// the sixteen classic ones, which each frontend gives its own: a cube
    /// of six levels each, then 24 greys.
    pub fn xterm_rgb(index: u8) -> Option<(u8, u8, u8)> {
        let level = |step: u8| if step == 0 { 0 } else { 55 + 40 * step };
        match index {
            0..16 => None,
            16..232 => {
                let cube = index - 16;
                Some((level(cube / 36), level(cube / 6 % 6), level(cube % 6)))
            }
            232.. => {
                let grey = 8 + 10 * (index - 232);
                Some((grey, grey, grey))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
    pub faint: bool,
    pub italic: bool,
    pub underline: bool,
    pub blink: bool,
    pub inverse: bool,
    pub strike: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub style: Style,
}

/// One line of output as a run of uniformly styled spans.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Line {
    pub spans: Vec<Span>,
    /// Parts of the line that can be clicked, when the server marked any.
    pub links: Vec<LineLink>,
    /// The frame the server sent the line to, if not among the rest.
    pub dest: Option<String>,
}

/// Where a link leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// A command to send to the server.
    Send(String),
    /// A web address to open.
    Url(String),
    /// Several commands to choose from, each with what it is called:
    /// the first is the one a click sends.
    Menu(Vec<(String, String)>),
    /// A command to put in the command line, to be finished there.
    Prompt(String),
}

/// A clickable part of a line: a byte range of [].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineLink {
    pub range: std::ops::Range<usize>,
    pub target: LinkTarget,
    /// What it is for, to say when pointed at; empty if not said.
    pub hint: String,
    /// The name the server can later take it away by; empty if none.
    pub name: String,
}

impl Line {
    /// The line without styling: what triggers match and speech reads.
    pub fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// Changes the style of the text between two byte offsets of
    /// [`Self::text`], splitting spans where the range cuts through them.
    /// Offsets that fall inside a character are moved back to its start.
    pub fn restyle(&mut self, range: std::ops::Range<usize>, change: impl Fn(&mut Style)) {
        if range.start >= range.end {
            return;
        }
        let mut spans = Vec::with_capacity(self.spans.len() + 2);
        let mut offset = 0;
        for span in self.spans.drain(..) {
            let end = offset + span.text.len();
            let floor = |at: usize| {
                let mut at = at.clamp(offset, end) - offset;
                while !span.text.is_char_boundary(at) {
                    at -= 1;
                }
                at
            };
            let (from, to) = (floor(range.start), floor(range.end));
            let mut styled = span.style;
            change(&mut styled);
            for (text, style) in [
                (&span.text[..from], span.style),
                (&span.text[from..to], styled),
                (&span.text[to..], span.style),
            ] {
                if !text.is_empty() {
                    spans.push(Span {
                        text: text.to_owned(),
                        style,
                    });
                }
            }
            offset = end;
        }
        self.spans = spans;
    }

    /// Cuts the line at a byte offset of [`Self::text`], which must be where
    /// a character starts: it keeps what is before, and gives what is from
    /// there on, each in its style. Links go with their part; one cut
    /// through stays with the first.
    pub fn split_off(&mut self, at: usize) -> Line {
        // Within a character, at its start.
        let text = self.text();
        let mut at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        let mut rest = Line {
            dest: self.dest.clone(),
            ..Line::default()
        };
        let mut offset = 0;
        let mut kept = Vec::with_capacity(self.spans.len());
        for mut span in self.spans.drain(..) {
            let end = offset + span.text.len();
            if end <= at {
                kept.push(span);
            } else if offset >= at {
                rest.spans.push(span);
            } else {
                let after = span.text.split_off(at - offset);
                rest.spans.push(Span {
                    text: after,
                    style: span.style,
                });
                kept.push(span);
            }
            offset = end;
        }
        self.spans = kept;
        let (mut stay, go): (Vec<LineLink>, Vec<LineLink>) =
            self.links.drain(..).partition(|link| link.range.start < at);
        // One cut through ends where the line now does.
        for link in &mut stay {
            link.range.end = link.range.end.min(at);
        }
        self.links = stay;
        rest.links = (go.into_iter())
            .map(|mut link| {
                link.range = link.range.start - at..link.range.end - at;
                link
            })
            .collect();
        rest
    }

    /// Puts `text` in place of what is between two byte offsets of
    /// [`Self::text`], moving offsets inside a character back to its start,
    /// in the style of what begins there. Links keep to their words; those
    /// it cuts through go. An inverted range does nothing.
    pub fn replace(&mut self, range: std::ops::Range<usize>, text: &str) {
        if range.start > range.end {
            return;
        }
        let full = self.text();
        let floor = |at: usize| {
            let mut at = at.min(full.len());
            while !full.is_char_boundary(at) {
                at -= 1;
            }
            at
        };
        let (start, range_end) = (floor(range.start), floor(range.end));
        let mut spans: Vec<Span> = Vec::with_capacity(self.spans.len() + 2);
        let mut offset = 0;
        let mut put = false;
        for span in self.spans.drain(..) {
            let end = offset + span.text.len();
            let inside = |at: usize| at.clamp(offset, end) - offset;
            let (from, to) = (inside(start), inside(range_end));
            // Where it begins, or at the very end of the line.
            let here = !put && (offset..end).contains(&start);
            for (text, style) in [
                (&span.text[..from], span.style),
                (if here { text } else { "" }, span.style),
                (&span.text[to..], span.style),
            ] {
                if !text.is_empty() {
                    let text = text.to_owned();
                    spans.push(Span { text, style });
                }
            }
            put |= here;
            offset = end;
        }
        if !put && !text.is_empty() {
            let style = spans.last().map(|span| span.style).unwrap_or_default();
            let text = text.to_owned();
            spans.push(Span { text, style });
        }
        self.spans = spans;
        let moved = |at: usize| at + text.len() - (range_end - start);
        self.links.retain_mut(|link| {
            let before = link.range.end <= start;
            let after = link.range.start >= range_end;
            if after {
                link.range = moved(link.range.start)..moved(link.range.end);
            }
            before || after
        });
    }

    pub fn push(&mut self, ch: char, style: Style) {
        match self.spans.last_mut() {
            Some(span) if span.style == style => span.text.push(ch),
            _ => self.spans.push(Span {
                text: ch.to_string(),
                style,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restyle_splits_spans_at_the_range() {
        let red = Style {
            fg: Color::Indexed(1),
            ..Style::default()
        };
        let mut line = Line::default();
        "An ".chars().for_each(|ch| line.push(ch, Style::default()));
        "orco ñu".chars().for_each(|ch| line.push(ch, red));
        // Byte 9 is in the middle of "ñ", so the range ends before it.
        line.restyle(3..9, |style| style.bold = true);
        let parts: Vec<(&str, bool, Color)> = (line.spans.iter())
            .map(|span| (span.text.as_str(), span.style.bold, span.style.fg))
            .collect();
        assert_eq!(
            parts,
            [
                ("An ", false, Color::Default),
                ("orco ", true, Color::Indexed(1)),
                ("ñu", false, Color::Indexed(1)),
            ]
        );
        assert_eq!(line.text(), "An orco ñu");
        line.restyle(100..200, |style| style.italic = true);
        assert_eq!(line.spans.len(), 3);
    }

    #[test]
    fn replace_keeps_the_rest_as_it_was() {
        let red = Style {
            fg: Color::Indexed(1),
            ..Style::default()
        };
        let link = |range| LineLink {
            range,
            target: LinkTarget::Send("x".into()),
            hint: String::new(),
            name: String::new(),
        };
        let made = || {
            let mut line = Line::default();
            "An ".chars().for_each(|ch| line.push(ch, Style::default()));
            "orc".chars().for_each(|ch| line.push(ch, red));
            " is here"
                .chars()
                .for_each(|ch| line.push(ch, Style::default()));
            line.links = vec![link(0..2), link(3..6), link(10..14)];
            line
        };
        let replaced = |range: std::ops::Range<usize>, text: &str| {
            let mut line = made();
            line.replace(range, text);
            let links: Vec<std::ops::Range<usize>> =
                line.links.iter().map(|link| link.range.clone()).collect();
            let styled: Vec<bool> = line.spans.iter().map(|span| span.style == red).collect();
            (line.text(), links, styled)
        };
        // In the style of what begins there; links after it move with it.
        assert_eq!(
            replaced(3..6, "goblin"),
            (
                "An goblin is here".into(),
                vec![0..2, 13..17],
                vec![false, true, false]
            )
        );
        // Across spans, to nothing, the whole, and at the end.
        assert_eq!(replaced(0..7, "").0, "is here");
        assert_eq!(
            replaced(0..14, "Nothing."),
            ("Nothing.".into(), vec![], vec![false])
        );
        assert_eq!(replaced(14..14, "!").0, "An orc is here!");
    }

    #[test]
    fn replace_clamps_char_boundaries_and_ignores_inverted_ranges() {
        let mut line = Line::default();
        "un ñu"
            .chars()
            .for_each(|ch| line.push(ch, Style::default()));
        // Inverted range is a no-op.
        #[allow(clippy::reversed_empty_ranges)]
        line.replace(5..2, "X");
        assert_eq!(line.text(), "un ñu");
        // Byte 4 is inside the two-byte 'ñ' (bytes 3..5); both ends floor cleanly.
        line.replace(4..100, "oso");
        assert_eq!(line.text(), "un oso");
    }
}
