// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

mod canvas;
mod console;
mod editor;
mod keys;
mod plot;
mod port;
mod scripts;
mod transfer;
mod turtle;

use alloc::string::String;
use alloc::vec::Vec;
use console::Colors;
use editor::Editor;
use graphite_ui::color::{NEUTRAL_600, RED_500};
use graphite_ui::{Font, Icon, Ui};
use librecalc_i18n::Lang;
use n0120_hardware::keyboard::Key;
use port::Outcome;

librecalc_abi::app!(
    "apps.python",
    main,
    graphite_ui::app_icon(Icon::SquareTerminal, NEUTRAL_600)
);

const PROMPT: &str = ">>> ";
const MORE: &str = "... ";

enum Screen {
    Scripts,
    Name {
        name: String,
        renaming: Option<String>,
        error: Option<&'static str>,
    },
    Editor {
        file: String,
        editor: Editor,
    },
    Shell,
}

#[derive(Clone)]
enum Popup {
    None,
    Options(String),
    Delete(String),
    Toolbox,
    Category(usize),
    Message(&'static str),
}

#[derive(Default)]
struct Shell {
    input: String,
    block: String,
    scroll: usize,
}

impl Shell {
    fn prompt(&self) -> &'static str {
        if self.block.is_empty() { PROMPT } else { MORE }
    }

    fn submit(&mut self) {
        let mut line = core::mem::take(&mut self.input);
        if line.trim().is_empty() {
            line.clear();
        }
        console::print(self.prompt());
        console::print(&line);
        console::print("\n");
        if !self.block.is_empty() {
            self.block.push('\n');
        }
        self.block.push_str(&line);
        if port::needs_more(&self.block) {
            self.input = next_indent(&line);
            return;
        }
        let source = core::mem::take(&mut self.block);
        if !source.trim().is_empty() {
            run(&source, true, "");
        }
    }
}

fn run(source: &str, repl: bool, name: &str) -> Outcome {
    console::draw_live(None);
    let outcome = port::exec(source, repl, name);
    canvas::finish();
    outcome
}

fn next_indent(line: &str) -> String {
    let mut indent: String = line.chars().take_while(|&c| c == ' ').collect();
    if line.trim_end().ends_with(':') {
        indent.push_str("    ");
    }
    indent
}

enum Target<'a> {
    Shell(&'a mut String),
    Editor(&'a mut Editor),
}

impl Target<'_> {
    fn insert(&mut self, text: &str) {
        match self {
            Target::Shell(input) => input.push_str(text),
            Target::Editor(editor) => editor.insert(text),
        }
    }
}

fn main() -> u32 {
    let s = Lang::current();
    let ready = port::init().is_ok();
    if !ready {
        console::print(s.t("python.no_memory"));
        console::print("\n");
    }
    let mut screen = Screen::Scripts;
    let mut popup = Popup::None;
    let mut shell = Shell::default();
    let mut files = scripts::list();
    let mut toolbox_focus = 0;

    graphite_ui::run(|ui| {
        let theme = ui.theme;
        let colors = Colors {
            background: theme.background,
            text: theme.text,
            secondary: theme.secondary,
            accent: theme.accent,
        };
        console::COLORS.with(|current| *current = colors);
        let idle = matches!(popup, Popup::None);
        let mut next = None;
        let mut target = None;
        if idle && matches!(screen, Screen::Scripts | Screen::Shell) {
            let (action, wait) = transfer::poll();
            ui.repaint_after(wait);
            match action {
                transfer::Action::None => {}
                transfer::Action::Changed => files = scripts::list(),
                transfer::Action::Run(file) if ready => {
                    files = scripts::list();
                    run(&scripts::load(&file).unwrap_or_default(), false, &file);
                    next = Some(Screen::Shell);
                    ui.repaint_all();
                }
                transfer::Action::Run(_) => {}
            }
        }

        match &mut screen {
            Screen::Scripts => {
                if idle && ui.take(Key::Back) {
                    let _ = librecalc_abi::exit(0);
                }
                ui.status_bar(s.t("apps.python"));
                ui.column()
                    .scroll()
                    .grow(1)
                    .padding(10, 4)
                    .gap(6)
                    .show(|ui| {
                        for file in &files {
                            ui.list_row(Icon::FileCode, file, "")
                                .on_click(|| popup = Popup::Options(file.clone()));
                        }
                        ui.list_row(Icon::Plus, s.t("python.new_script"), "")
                            .on_click(|| {
                                next = Some(Screen::Name {
                                    name: String::new(),
                                    renaming: None,
                                    error: None,
                                })
                            });
                        ui.list_row(Icon::SquareTerminal, s.t("python.shell"), "")
                            .on_click(|| next = Some(Screen::Shell));
                    });
            }
            Screen::Name {
                name,
                renaming,
                error,
            } => {
                ui.status_bar(s.t("python.name_title"));
                if idle && ui.take(Key::Back) {
                    next = Some(Screen::Scripts);
                } else if idle && (ui.take(Key::EXE) || ui.take(Key::OK)) {
                    match name_script(name, renaming.as_deref(), &files) {
                        Ok((file, editor)) => {
                            files = scripts::list();
                            next = Some(match editor {
                                Some(editor) => Screen::Editor { file, editor },
                                None => Screen::Scripts,
                            });
                        }
                        Err(problem) => *error = Some(problem),
                    }
                }
                let secondary = ui.theme.secondary;
                ui.column().padding(12, 8).gap(8).show(|ui| {
                    ui.text(s.t("python.name_hint"))
                        .font(Font::Small)
                        .color(secondary);
                    ui.text_field("snake", name).on_change(|changed| {
                        *name = changed;
                        *error = None;
                    });
                    if let Some(problem) = error {
                        ui.text(s.t(problem)).font(Font::Small).color(RED_500);
                    }
                });
            }
            Screen::Editor { file, editor } => {
                ui.status_bar(file);
                if idle {
                    if let Some(text) = keys::typed(ui) {
                        editor.insert(text);
                    } else if let Some(pasted) = ui.take_paste() {
                        editor.insert(&pasted);
                    } else if ui.take(Key::EXE) || ui.take(Key::OK) {
                        editor.newline();
                    } else if ui.take(Key::Backspace) {
                        match ui.held(Key::ShiftOn) {
                            true => editor.clear_line(),
                            false => editor.backspace(),
                        }
                    } else if ui.take(Key::Left) {
                        editor.left();
                    } else if ui.take(Key::Right) {
                        editor.right();
                    } else if ui.take(Key::Up) {
                        editor.vertical(if ui.held(Key::ShiftOn) {
                            -(Editor::rows() as isize)
                        } else {
                            -1
                        });
                    } else if ui.take(Key::Down) {
                        editor.vertical(if ui.held(Key::ShiftOn) {
                            Editor::rows() as isize
                        } else {
                            1
                        });
                    } else if ui.take(Key::Toolbox) {
                        popup = Popup::Toolbox;
                    } else if ui.take(Key::Back) {
                        let mut source = editor.text();
                        if source.is_empty() {
                            source.push('\n');
                        }
                        match scripts::save(file, &source) {
                            Ok(()) => next = Some(Screen::Scripts),
                            Err(error) => popup = Popup::Message(scripts::error_message(error)),
                        }
                    }
                }
                ui.shapes(console::WIDTH, console::HEIGHT, editor.commands(colors));
                target = Some(Target::Editor(editor));
            }
            Screen::Shell => {
                ui.status_bar(s.t("python.shell"));
                if idle {
                    shell_keys(ui, &mut shell, ready, &mut popup, &mut next);
                }
                let mut input = String::from(shell.prompt());
                input.push_str(&shell.input);
                let (lines, cursor) = console::visible(Some(&input), &mut shell.scroll);
                ui.shapes(
                    console::WIDTH,
                    console::HEIGHT,
                    console::commands(&lines, cursor, colors),
                );
                target = Some(Target::Shell(&mut shell.input));
            }
        }

        match popup.clone() {
            Popup::None => {}
            Popup::Options(file) => {
                let items = [
                    s.t("python.run"),
                    s.t("python.edit"),
                    s.t("python.rename"),
                    s.t("python.delete"),
                ];
                ui.menu(&file, &items).on_change(|picked| {
                    popup = Popup::None;
                    match picked {
                        Some(0) if ready => {
                            let source = scripts::load(&file).unwrap_or_default();
                            run(&source, false, &file);
                            next = Some(Screen::Shell);
                            ui.repaint_all();
                        }
                        Some(1) => {
                            let source = scripts::load(&file).unwrap_or_default();
                            next = Some(Screen::Editor {
                                file,
                                editor: Editor::new(&source),
                            });
                        }
                        Some(2) => {
                            let name = String::from(file.strip_suffix(".py").unwrap_or(&file));
                            next = Some(Screen::Name {
                                name,
                                renaming: Some(file),
                                error: None,
                            });
                        }
                        Some(3) => popup = Popup::Delete(file),
                        _ => {}
                    }
                });
            }
            Popup::Delete(file) => {
                let title = s.t("python.delete_title").replace("{file}", &file);
                let buttons = [s.t("python.cancel"), s.t("python.delete")];
                ui.dialog(&title, s.t("python.delete_message"), &buttons)
                    .on_change(|picked| {
                        popup = Popup::None;
                        if picked == 1 {
                            scripts::delete(&file);
                            files = scripts::list();
                        }
                    });
            }
            Popup::Message(message) => {
                ui.dialog(s.t(message), "", &["OK"])
                    .on_change(|_| popup = Popup::None);
            }
            Popup::Toolbox => {
                let mut picked_category = false;
                ui.menu(s.t("python.toolbox"), s.list("python.toolbox_categories"))
                    .on_change(|picked| {
                        picked_category = picked.is_some();
                        popup = picked.map_or(Popup::None, Popup::Category);
                    });
                if picked_category {
                    toolbox_focus = ui.focus;
                    ui.set_focus(0);
                }
            }
            Popup::Category(index) => {
                let labels: Vec<&str> = keys::TOOLBOX[index]
                    .iter()
                    .map(|snippet| keys::label(snippet))
                    .collect();
                ui.menu(s.list("python.toolbox_categories")[index], &labels)
                    .on_change(|picked| {
                        popup = Popup::None;
                        match (picked, target.as_mut()) {
                            (None, _) => popup = Popup::Toolbox,
                            (Some(item), Some(target)) => {
                                target.insert(keys::TOOLBOX[index][item])
                            }
                            _ => {}
                        }
                    });
                if matches!(popup, Popup::Toolbox) {
                    ui.set_focus(toolbox_focus);
                }
            }
        }

        if let Some(screen_next) = next {
            screen = screen_next;
            ui.set_focus(0);
        }
    })
}

fn shell_keys(
    ui: &mut Ui,
    shell: &mut Shell,
    ready: bool,
    popup: &mut Popup,
    next: &mut Option<Screen>,
) {
    let rows = console::rows();
    let mut typed = true;
    if let Some(text) = keys::typed(ui) {
        shell.input.push_str(text);
    } else if let Some(pasted) = ui.take_paste() {
        shell.input.push_str(pasted.lines().next().unwrap_or(""));
    } else if ui.take(Key::EXE) || ui.take(Key::OK) {
        if ready {
            shell.submit();
            ui.repaint_all();
        }
    } else if ui.take(Key::Backspace) {
        match ui.held(Key::ShiftOn) {
            true => shell.input.clear(),
            false => _ = shell.input.pop(),
        }
    } else if ui.take(Key::Toolbox) {
        *popup = Popup::Toolbox;
    } else if ui.take(Key::Back) {
        *next = Some(Screen::Scripts);
    } else {
        typed = false;
        if ui.take(Key::Up) {
            shell.scroll += 1;
        } else if ui.take(Key::Down) {
            shell.scroll = shell.scroll.saturating_sub(1);
        } else if ui.take(Key::Left) {
            shell.scroll += rows;
        } else if ui.take(Key::Right) {
            shell.scroll = shell.scroll.saturating_sub(rows);
        }
    }
    if typed {
        shell.scroll = 0;
    }
}

fn name_script(
    name: &str,
    renaming: Option<&str>,
    files: &[String],
) -> Result<(String, Option<Editor>), &'static str> {
    let file = scripts::file_name(name.trim()).ok_or("python.invalid_name")?;
    if Some(file.as_str()) == renaming {
        return Ok((file, None));
    }
    if files.contains(&file) {
        return Err("python.name_taken");
    }
    match renaming {
        Some(old) => {
            scripts::rename(old, &file).map_err(scripts::error_message)?;
            Ok((file, None))
        }
        None => {
            scripts::save(&file, scripts::TEMPLATE).map_err(scripts::error_message)?;
            let mut editor = Editor::new(scripts::TEMPLATE);
            editor.vertical(1);
            Ok((file, Some(editor)))
        }
    }
}
