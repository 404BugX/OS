// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::Ui;
use n0120_hardware::keyboard::{self, InputMode, Key};

// (key, plain, with SHIFT). ALPHA types the letters printed on the keys, as in text fields.
const KEYS: [(Key, &str, &str); 35] = [
    (Key::XNT, "x", ""),
    (Key::Var, "", ""),
    (Key::Toolbox, "", ""),
    (Key::Backspace, "", ""),
    (Key::Exp, "exp(", "["),
    (Key::Ln, "log(", "]"),
    (Key::Log, "log10(", "{"),
    (Key::Imaginary, "1j", "}"),
    (Key::Comma, ",", "_"),
    (Key::Power, "**", "^"),
    (Key::Sin, "sin(", "asin("),
    (Key::Cos, "cos(", "acos("),
    (Key::Tan, "tan(", "atan("),
    (Key::Pi, "pi", "="),
    (Key::Sqrt, "sqrt(", "<"),
    (Key::Square, "**2", ">"),
    (Key::Seven, "7", ""),
    (Key::Eight, "8", ""),
    (Key::Nine, "9", ""),
    (Key::LeftParenthesis, "(", ""),
    (Key::RightParenthesis, ")", ""),
    (Key::Four, "4", ""),
    (Key::Five, "5", ""),
    (Key::Six, "6", ""),
    (Key::Multiplication, "*", ""),
    (Key::Division, "/", ""),
    (Key::One, "1", ""),
    (Key::Two, "2", ""),
    (Key::Three, "3", ""),
    (Key::Plus, "+", ""),
    (Key::Minus, "-", ""),
    (Key::Zero, "0", ""),
    (Key::Dot, ".", ""),
    (Key::EE, "e", ""),
    (Key::Ans, "", ""),
];

fn text(key: Key, shift: bool, alpha: bool) -> Option<&'static str> {
    if alpha {
        return keyboard::text(key as u8, shift, true, InputMode::Text);
    }
    let &(_, plain, shifted) = KEYS.iter().find(|entry| entry.0 as u8 == key as u8)?;
    Some(if shift { shifted } else { plain }).filter(|text| !text.is_empty())
}

pub fn typed(ui: &mut Ui) -> Option<&'static str> {
    let shift = ui.held(Key::ShiftOn);
    let alpha = ui.held(Key::AlphaOn) || ui.held(Key::AlphaLock);
    for &(key, ..) in &KEYS {
        if ui.pressed(key)
            && let Some(typed) = text(key, shift, alpha)
        {
            ui.take(key);
            return Some(typed);
        }
    }
    None
}

pub fn typed_raw(pressed: u64, keys: u64) -> Option<&'static str> {
    let shift = Key::ShiftOn.is_pressed(keys);
    let alpha = Key::AlphaOn.is_pressed(keys) || Key::AlphaLock.is_pressed(keys);
    KEYS.iter()
        .filter(|entry| entry.0.is_pressed(pressed))
        .find_map(|entry| text(entry.0, shift, alpha))
}

pub const TOOLBOX: [&[&str]; 11] = [
    &[
        "#", "'", "\"", ":", ";", "&", "|", "~", "@", "\\", "==", "!=", "<=", ">=", "+=", "-=",
        "    ",
    ],
    &[
        "if ",
        "elif ",
        "else:",
        "for i in range(",
        "while ",
        "def ",
        "return ",
        "break",
        "continue",
        "pass",
        "try:",
        "except:",
        "lambda ",
        "global ",
        "import ",
        "from ",
    ],
    &["True", "False", "None", "and ", "or ", "not ", "in ", "is "],
    &[
        "print(", "input(", "len(", "range(", "int(", "float(", "str(", "abs(", "round(", "min(",
        "max(", "sum(", "list(", "sorted(", ".append(",
    ],
    &[
        "from math import *",
        "from kandinsky import *",
        "from ion import *",
        "from time import *",
        "from random import *",
        "from cmath import *",
        "from turtle import *",
        "import matplotlib.pyplot as plt",
        "import numpy as np",
    ],
    &[
        "fill_rect(",
        "set_pixel(",
        "get_pixel(",
        "draw_string(",
        "color(",
    ],
    &[
        "keydown(",
        "KEY_OK",
        "KEY_EXE",
        "KEY_LEFT",
        "KEY_RIGHT",
        "KEY_UP",
        "KEY_DOWN",
        "KEY_BACKSPACE",
        "sleep(",
        "monotonic(",
    ],
    &[
        "randint(",
        "random()",
        "choice(",
        "randrange(",
        "uniform(",
        "seed(",
    ],
    &[
        "forward(",
        "backward(",
        "right(",
        "left(",
        "goto(",
        "setheading(",
        "circle(",
        "speed(",
        "position()",
        "heading()",
        "pendown()",
        "penup()",
        "pensize(",
        "color(",
        "colormode(",
        "showturtle()",
        "hideturtle()",
        "write(",
        "reset()",
    ],
    &[
        "plt.plot(",
        "plt.scatter(",
        "plt.bar(",
        "plt.hist(",
        "plt.arrow(",
        "plt.text(",
        "plt.axis(",
        "plt.grid(",
        "plt.show()",
    ],
    &[
        "np.array(",
        "np.arange(",
        "np.linspace(",
        "np.zeros(",
        "np.ones(",
        "np.sum(",
        "np.mean(",
        "np.std(",
        "np.min(",
        "np.max(",
        "np.sort(",
        "np.polyfit(",
        "np.polyval(",
        "np.dot(",
        "np.linalg.inv(",
        "np.linalg.det(",
        "np.sin(",
        "np.cos(",
        "np.exp(",
        "np.sqrt(",
    ],
];

pub fn label(snippet: &str) -> &str {
    if snippet.trim().is_empty() {
        "tab (4 spaces)"
    } else {
        snippet
    }
}
