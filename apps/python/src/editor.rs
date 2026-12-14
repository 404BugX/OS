// SPDX-License-Identifier: GPL-3.0-only

use crate::console::{Colors, HEIGHT, WIDTH};
use alloc::string::String;
use alloc::vec::Vec;
use graphite_ui::color::{AMBER_600, EMERALD_600};
use graphite_ui::{Command, Font, Shape};
use n0120_hardware::Rect;

const PADDING: (i16, i16) = (8, 4);
const INDENT: &str = "    ";
const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

pub struct Editor {
    lines: Vec<String>,
    row: usize,
    column: usize,
    top: usize,
    left: i16,
}

fn width(text: &str) -> i16 {
    graphite_ui::text_size(text, Font::Small).width
}

impl Editor {
    pub fn new(source: &str) -> Self {
        let lines = source.split('\n').map(String::from).collect();
        Self {
            lines,
            row: 0,
            column: 0,
            top: 0,
            left: 0,
        }
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    fn line(&mut self) -> &mut String {
        &mut self.lines[self.row]
    }

    pub fn insert(&mut self, text: &str) {
        for (index, part) in text.split('\n').enumerate() {
            if index > 0 {
                self.newline();
            }
            let column = self.column;
            self.line().insert_str(column, part);
            self.column += part.len();
        }
    }

    pub fn newline(&mut self) {
        let column = self.column;
        let before = &self.lines[self.row][..column];
        let mut indent: String = before.chars().take_while(|&c| c == ' ').collect();
        if before.trim_end().ends_with(':') {
            indent.push_str(INDENT);
        }
        let rest = self.line().split_off(column);
        self.row += 1;
        self.column = indent.len();
        indent.push_str(rest.trim_start_matches(' '));
        self.lines.insert(self.row, indent);
    }

    pub fn backspace(&mut self) {
        let column = self.column;
        if column == 0 {
            if self.row > 0 {
                let line = self.lines.remove(self.row);
                self.row -= 1;
                self.column = self.lines[self.row].len();
                self.line().push_str(&line);
            }
            return;
        }
        let before = &self.lines[self.row][..column];
        let start = if before.bytes().all(|b| b == b' ') {
            column - (column - 1) % INDENT.len() - 1
        } else {
            before
                .char_indices()
                .next_back()
                .map_or(0, |(index, _)| index)
        };
        self.line().replace_range(start..column, "");
        self.column = start;
    }

    pub fn clear_line(&mut self) {
        self.line().clear();
        self.column = 0;
    }

    pub fn left(&mut self) {
        let line = &self.lines[self.row];
        if let Some((index, _)) = line[..self.column].char_indices().next_back() {
            self.column = index;
        } else if self.row > 0 {
            self.row -= 1;
            self.column = self.lines[self.row].len();
        }
    }

    pub fn right(&mut self) {
        let line = &self.lines[self.row];
        if let Some(character) = line[self.column..].chars().next() {
            self.column += character.len_utf8();
        } else if self.row + 1 < self.lines.len() {
            self.row += 1;
            self.column = 0;
        }
    }

    pub fn vertical(&mut self, rows: isize) {
        let x = width(&self.lines[self.row][..self.column]);
        let row = self
            .row
            .saturating_add_signed(rows)
            .min(self.lines.len() - 1);
        if row == self.row {
            self.column = if rows < 0 { 0 } else { self.lines[row].len() };
            return;
        }
        self.row = row;
        let line = &self.lines[row];
        let mut used = 0;
        self.column = line.len();
        for (index, character) in line.char_indices() {
            let mut buffer = [0; 4];
            let advance = width(character.encode_utf8(&mut buffer));
            if used + advance / 2 > x {
                self.column = index;
                break;
            }
            used += advance;
        }
    }

    pub fn rows() -> usize {
        ((HEIGHT - 2 * PADDING.1) / crate::console::line_height()).max(1) as usize
    }

    pub fn commands(&mut self, colors: Colors) -> Vec<Command> {
        let rows = Self::rows();
        self.top = self
            .top
            .min(self.row)
            .max((self.row + 1).saturating_sub(rows));
        let room = WIDTH - 2 * PADDING.0 - 2;
        let x = width(&self.lines[self.row][..self.column]);
        self.left = self.left.min(x).max(x - room);

        let height = crate::console::line_height();
        let clip = Rect {
            x: 0,
            y: 0,
            width: WIDTH,
            height: HEIGHT,
        };
        let mut commands = Vec::new();
        for (index, line) in self.lines.iter().enumerate().skip(self.top).take(rows) {
            let y = PADDING.1 + (index - self.top) as i16 * height;
            let mut x = PADDING.0 - self.left;
            for (token, kind) in tokens(line) {
                let size = graphite_ui::text_size(token, Font::Small);
                if x + size.width > 0 && x < WIDTH && !token.trim().is_empty() {
                    let color = match kind {
                        Token::Keyword => colors.accent,
                        Token::String => EMERALD_600,
                        Token::Number => AMBER_600,
                        Token::Comment => colors.secondary,
                        Token::Other => colors.text,
                    };
                    commands.push(Command {
                        rect: Rect { x, y, ..size },
                        clip,
                        color,
                        shape: Shape::Text(token.into(), Font::Small),
                    });
                }
                x += size.width;
            }
            if index == self.row {
                let x = PADDING.0 - self.left + width(&line[..self.column]);
                commands.push(Command {
                    rect: Rect {
                        x,
                        y,
                        width: 1,
                        height,
                    },
                    clip,
                    color: colors.accent,
                    shape: Shape::Fill {
                        radius: 0,
                        alpha: 255,
                    },
                });
            }
        }
        commands
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Token {
    Keyword,
    String,
    Number,
    Comment,
    Other,
}

fn tokens(line: &str) -> Vec<(&str, Token)> {
    let mut tokens = Vec::new();
    let mut rest = line;
    while let Some(first) = rest.chars().next() {
        let (length, kind) = if first == '#' {
            (rest.len(), Token::Comment)
        } else if first == '"' || first == '\'' {
            let end = rest[1..].find(first).map_or(rest.len(), |end| end + 2);
            (end, Token::String)
        } else if first.is_ascii_alphabetic() || first == '_' {
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            let kind = if KEYWORDS.contains(&&rest[..end]) {
                Token::Keyword
            } else {
                Token::Other
            };
            (end, kind)
        } else if first.is_ascii_digit() {
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
                .unwrap_or(rest.len());
            (end, Token::Number)
        } else {
            let end = rest
                .find(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '#' | '"' | '\''))
                .unwrap_or(rest.len());
            (end.max(first.len_utf8()), Token::Other)
        };
        tokens.push((&rest[..length], kind));
        rest = &rest[length..];
    }
    tokens
}
