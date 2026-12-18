// SPDX-License-Identifier: GPL-3.0-only

use crate::editor;
use crate::port::Global;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use graphite_ui::color::RED_500;
use graphite_ui::{Command, Font, Shape, Theme};
use n0120_hardware::Rect;

const LIMIT: usize = 8 * 1024;
pub const TOP: i16 = 22;
pub const WIDTH: i16 = 320;
pub const HEIGHT: i16 = 240 - TOP;
const PADDING: (i16, i16) = (8, 4);
const LIVE_INTERVAL_US: u64 = 50_000;

/// What a console line is: output, a traceback, a note like the banner, or what was entered
/// after the prompt.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Output,
    Error,
    Note,
    Input,
}

#[derive(Clone, Copy)]
pub struct Style {
    pub theme: Theme,
    pub font: Font,
}

pub static STYLE: Global<Style> = Global::new(Style {
    theme: graphite_ui::DARK,
    font: Font::Code,
});
/// The console's lines; the last one is unfinished.
static LOG: Global<Vec<(Kind, String)>> = Global::new(Vec::new());
static LAST_LIVE: Global<u64> = Global::new(0);

pub fn print(text: &str, kind: Kind) {
    LOG.with(|log| {
        // Prompts, notes and tracebacks start on a line of their own.
        if log
            .last()
            .is_none_or(|line| kind != Kind::Output && line.0 != kind && !line.1.is_empty())
        {
            log.push((kind, String::new()));
        }
        for (index, part) in text.split('\n').enumerate() {
            if index > 0 {
                log.push((kind, String::new()));
            }
            let line = log.last_mut().unwrap();
            if line.1.is_empty() {
                line.0 = kind;
            }
            line.1.push_str(part);
        }
        let mut size: usize = log.iter().map(|line| line.1.len() + 1).sum();
        while size > LIMIT && log.len() > 1 {
            size -= log.remove(0).1.len() + 1;
        }
        // A line printed without end keeps only its last LIMIT bytes.
        if size > LIMIT
            && let Some((_, line)) = log.last_mut()
        {
            let mut cut = size - LIMIT;
            while !line.is_char_boundary(cut) {
                cut += 1;
            }
            line.drain(..cut);
        }
    });
}

/// The width of a character and the height of a line.
pub fn metrics(font: Font) -> (i16, i16) {
    let size = graphite_ui::text_size("0", font);
    (size.width, size.height)
}

pub fn rows(style: Style) -> usize {
    ((HEIGHT - 2 * PADDING.1) / metrics(style.font).1).max(1) as usize
}

/// `chars` from `x`, one text command per stretch of a color; spaces join any stretch.
pub fn text(
    chars: &[char],
    colors: &[u16],
    (x, y): (i16, i16),
    font: Font,
    clip: Rect,
    commands: &mut Vec<Command>,
) {
    let width = metrics(font).0;
    let mut start = 0;
    while start < chars.len() {
        if chars[start] == ' ' {
            start += 1;
            continue;
        }
        let color = colors[start];
        let end = (start..chars.len())
            .find(|&index| chars[index] != ' ' && colors[index] != color)
            .unwrap_or(chars.len());
        let text: String = chars[start..end].iter().collect();
        commands.push(Command {
            rect: Rect {
                x: x + start as i16 * width,
                y,
                ..graphite_ui::text_size(&text, font)
            },
            clip,
            color,
            shape: Shape::Text(text, font),
        });
        start = end;
    }
}

pub fn fill(rect: Rect, clip: Rect, color: u16) -> Command {
    Command {
        rect,
        clip,
        color,
        shape: Shape::Fill {
            radius: 0,
            alpha: 255,
        },
    }
}

/// The console's screen: the log, then `live` (the line being typed and its cursor), `scroll`
/// rows up from the bottom.
pub fn commands(
    live: Option<(Kind, &str, usize)>,
    scroll: &mut usize,
    style: Style,
) -> Vec<Command> {
    let (width, height) = metrics(style.font);
    let columns = ((WIDTH - 2 * PADDING.0) / width).max(1) as usize;
    let shown = rows(style);
    let mut lines = LOG.with(|log| log.clone());
    let open = lines.pop().filter(|line| !line.1.is_empty());
    // The prompt starts its own line; what input() reads continues the script's prompt.
    let cursor = match live {
        Some((Kind::Input, text, at)) => {
            lines.extend(open);
            lines.push((Kind::Input, text.into()));
            Some(at)
        }
        Some((kind, text, at)) => {
            let (kind, mut line) = open.unwrap_or((kind, String::new()));
            let at = line.chars().count() + at;
            line.push_str(text);
            lines.push((kind, line));
            Some(at)
        }
        None => {
            lines.extend(open);
            None
        }
    };
    let mut rows = Vec::new();
    for (kind, line) in &lines {
        let chars: Vec<char> = line.chars().collect();
        let colors = match kind {
            // The prompt, then the code colored as in the editor.
            Kind::Input => {
                let code = line.get(4..).unwrap_or("");
                let tokens = editor::tokens(code, &editor::modules([code]), &mut (0, None));
                let mut colors = vec![style.theme.accent; chars.len() - tokens.len()];
                colors.extend(tokens.into_iter().map(|token| editor::color(token, style)));
                colors
            }
            Kind::Error => vec![RED_500; chars.len()],
            Kind::Note => vec![style.theme.secondary; chars.len()],
            Kind::Output => vec![style.theme.text; chars.len()],
        };
        for start in (0..chars.len().max(1)).step_by(columns) {
            let end = (start + columns).min(chars.len());
            rows.push((chars[start..end].to_vec(), colors[start..end].to_vec()));
        }
    }
    *scroll = (*scroll).min(rows.len().saturating_sub(shown));
    let end = rows.len() - *scroll;
    let start = end.saturating_sub(shown);
    let clip = Rect {
        x: 0,
        y: 0,
        width: WIDTH,
        height: HEIGHT,
    };
    let y = |row: usize| PADDING.1 + (row - start) as i16 * height;
    let mut commands = Vec::new();
    for (row, (chars, colors)) in rows[start..end].iter().enumerate() {
        text(
            chars,
            colors,
            (PADDING.0, y(start + row)),
            style.font,
            clip,
            &mut commands,
        );
    }
    // The cursor sits on the last line, in the row its position wraps to.
    if let (Some(at), 0) = (cursor, *scroll) {
        let last = lines.last().map_or(0, |line| line.1.chars().count());
        let wrapped = last.div_ceil(columns).max(1);
        let row = (at / columns).min(wrapped - 1);
        if rows.len() - wrapped + row >= start {
            let rect = Rect {
                x: PADDING.0 + (at - row * columns) as i16 * width,
                y: y(rows.len() - wrapped + row),
                width: 1,
                height,
            };
            commands.push(fill(rect, clip, style.theme.accent));
        }
    }
    if *scroll > 0 {
        let track = HEIGHT - 2 * PADDING.1;
        let length = (track as usize * shown / rows.len()).max(8) as i16;
        let rect = Rect {
            x: WIDTH - 4,
            y: PADDING.1 + ((track - length) as usize * start / (rows.len() - shown)) as i16,
            width: 2,
            height: length,
        };
        commands.push(fill(rect, clip, style.theme.track));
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
    commands.insert(0, fill(area, area, background));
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

/// Draws the console straight to the screen while a script runs, with what input() reads.
pub fn draw_live(input: Option<(&str, usize)>) {
    let style = STYLE.with(|style| *style);
    let live = input.map(|(text, at)| (Kind::Output, text, at));
    draw_direct(
        commands(live, &mut 0, style),
        TOP,
        HEIGHT,
        style.theme.background,
    );
    LAST_LIVE.with(|last| *last = librecalc_abi::uptime().unwrap_or(0));
}

pub fn draw_live_throttled() {
    let now = librecalc_abi::uptime().unwrap_or(0);
    if now.saturating_sub(LAST_LIVE.with(|last| *last)) >= LIVE_INTERVAL_US {
        draw_live(None);
    }
}
