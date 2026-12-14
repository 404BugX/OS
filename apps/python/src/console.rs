// SPDX-License-Identifier: GPL-3.0-only

use crate::port::Global;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use graphite_ui::{Command, Font, Shape};
use n0120_hardware::Rect;

const LIMIT: usize = 8 * 1024;
pub const TOP: i16 = 22;
pub const WIDTH: i16 = 320;
pub const HEIGHT: i16 = 240 - TOP;
const PADDING: (i16, i16) = (8, 4);
const LIVE_INTERVAL_US: u64 = 50_000;

#[derive(Clone, Copy, Default)]
pub struct Colors {
    pub background: u16,
    pub text: u16,
    pub secondary: u16,
    pub accent: u16,
}

pub static COLORS: Global<Colors> = Global::new(Colors {
    background: 0,
    text: 0xFFFF,
    secondary: 0,
    accent: 0,
});
static LOG: Global<String> = Global::new(String::new());
static LAST_LIVE: Global<u64> = Global::new(0);

pub fn print(text: &str) {
    LOG.with(|log| {
        log.push_str(text);
        if log.len() > LIMIT + 1024 {
            let mut cut = log.len() - LIMIT;
            cut = log[cut..].find('\n').map_or(cut, |line| cut + line + 1);
            while !log.is_char_boundary(cut) {
                cut += 1;
            }
            log.drain(..cut);
        }
    });
}

pub fn line_height() -> i16 {
    graphite_ui::text_size("A", Font::Small).height.max(1)
}

pub fn rows() -> usize {
    ((HEIGHT - 2 * PADDING.1) / line_height()).max(1) as usize
}

fn width(text: &str) -> i16 {
    graphite_ui::text_size(text, Font::Small).width
}

fn wrap(line: &str, out: &mut Vec<String>) {
    let room = WIDTH - 2 * PADDING.0 - 2;
    if width(line) <= room {
        out.push(line.into());
        return;
    }
    let mut piece = String::new();
    let mut used = 0;
    for character in line.chars() {
        let mut buffer = [0; 4];
        let advance = width(character.encode_utf8(&mut buffer));
        if used + advance > room && !piece.is_empty() {
            out.push(core::mem::take(&mut piece));
            used = 0;
        }
        piece.push(character);
        used += advance;
    }
    out.push(piece);
}

pub fn visible(input: Option<&str>, scroll: &mut usize) -> (Vec<String>, bool) {
    let rows = rows();
    LOG.with(|log| {
        let (history, last) = match input {
            Some(input) if !log.ends_with('\n') => {
                let start = log.rfind('\n').map_or(0, |end| end + 1);
                let mut last = String::from(&log[start..]);
                last.push_str(input);
                (&log[..start], Some(last))
            }
            Some(input) => (log.as_str(), Some(String::from(input))),
            None => (log.as_str(), None),
        };
        let mut newest = Vec::new();
        if let Some(last) = &last {
            wrap(last, &mut newest);
        }
        let wanted = rows + *scroll;
        let mut older = Vec::new();
        let mut lines = history.strip_suffix('\n').unwrap_or(history).rsplit('\n');
        while !history.is_empty() && newest.len() + older.len() < wanted {
            let Some(line) = lines.next() else { break };
            let mut pieces = Vec::new();
            wrap(line, &mut pieces);
            older.extend(pieces.into_iter().rev());
        }
        let total = older.len() + newest.len();
        *scroll = (*scroll).min(total.saturating_sub(rows));
        let mut shown: Vec<String> = older.into_iter().rev().chain(newest).collect();
        let cursor = last.is_some() && *scroll == 0;
        shown.truncate(total - *scroll);
        let start = shown.len().saturating_sub(rows);
        shown.drain(..start);
        (shown, cursor)
    })
}

pub fn commands(lines: &[String], cursor: bool, colors: Colors) -> Vec<Command> {
    let height = line_height();
    let clip = Rect {
        x: 0,
        y: 0,
        width: WIDTH,
        height: HEIGHT,
    };
    let mut commands = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let y = PADDING.1 + index as i16 * height;
        let size = graphite_ui::text_size(line, Font::Small);
        commands.push(Command {
            rect: Rect {
                x: PADDING.0,
                y,
                ..size
            },
            clip,
            color: colors.text,
            shape: Shape::Text(line.clone(), Font::Small),
        });
        if cursor && index + 1 == lines.len() {
            commands.push(Command {
                rect: Rect {
                    x: PADDING.0 + size.width + 1,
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

pub fn draw_direct(mut commands: Vec<Command>, top: i16, height: i16, background: u16) {
    const ROWS: i16 = 16;
    let area = Rect {
        x: 0,
        y: top,
        width: WIDTH,
        height,
    };
    for command in &mut commands {
        command.rect.y += top;
        command.clip = Rect {
            y: command.clip.y + top,
            ..command.clip
        };
    }
    let fill = Command {
        rect: area,
        clip: area,
        color: background,
        shape: Shape::Fill {
            radius: 0,
            alpha: 255,
        },
    };
    commands.insert(0, fill);
    let mut pixels = vec![0u16; WIDTH as usize * ROWS as usize];
    for y in (top..top + height).step_by(ROWS as usize) {
        let strip = Rect {
            x: 0,
            y,
            width: WIDTH,
            height: ROWS.min(top + height - y),
        };
        let pixels = &mut pixels[..WIDTH as usize * strip.height as usize];
        graphite_ui::draw(&commands, pixels, strip);
        let _ = librecalc_abi::display_push_rect(strip, pixels);
    }
}

pub fn draw_live(input: Option<&str>) {
    let colors = COLORS.with(|colors| *colors);
    let (lines, cursor) = visible(input, &mut 0);
    draw_direct(
        commands(&lines, cursor, colors),
        TOP,
        HEIGHT,
        colors.background,
    );
    LAST_LIVE.with(|last| *last = librecalc_abi::uptime().unwrap_or(0));
}

pub fn draw_live_throttled() {
    let now = librecalc_abi::uptime().unwrap_or(0);
    if now.saturating_sub(LAST_LIVE.with(|last| *last)) >= LIVE_INTERVAL_US {
        draw_live(None);
    }
}
