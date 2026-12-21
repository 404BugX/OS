// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

use librecalc_i18n::Lang;

extern crate alloc;

mod icon;
mod install;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use graphite_ui::{Align, Font, Icon, Response, Ui, color::*};
use install::{APP_HEADER, Channel, Request};
use librecalc_abi::{AppHeader, ExternalAppHeader};
use n0120_hardware::keyboard::Key;

librecalc_abi::app!(
    "apps.home",
    main,
    graphite_ui::app_icon(Icon::BatteryFull, 0)
);

const LOW_BATTERY: u32 = 10;
const EXTERNAL_APP_COLOR: u16 = 0x632C;
const BLOCK: u32 = 64 * 1024;
const HIDDEN: &[u8] = b"home/hidden";
const ORDER: &[u8] = b"home/order";

/// The apps hidden from the grid, by name (the name key for built-in apps, their own name for
/// external ones), one a line in the store.
fn load(key: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(value) = librecalc_abi::store_get(key) {
        if let Ok(value) = core::str::from_utf8(value) {
            for name in value.split('\n') {
                if !name.is_empty() {
                    names.push(String::from(name));
                }
            }
        }
    }
    names
}

fn rank(order: &[String], name: &str) -> usize {
    order
        .iter()
        .position(|saved| saved == name)
        .unwrap_or(usize::MAX)
}

#[inline(never)]
fn is_hidden(hidden: &[String], name: &str) -> bool {
    hidden.iter().any(|hidden_name| hidden_name == name)
}

fn save(key: &[u8], names: &[String]) {
    if names.is_empty() {
        let _ = librecalc_abi::store_del(key);
        return;
    }
    let mut value = String::new();
    for (index, name) in names.iter().enumerate() {
        if index > 0 {
            value.push('\n');
        }
        value.push_str(name);
    }
    let _ = librecalc_abi::store_set(key, value.as_bytes());
}

/// The Toolbox menu: on an app (`Tile`), or the list of hidden apps (`Hidden`).
enum Menu {
    None,
    Tile(&'static str),
    Hidden,
}

enum HiddenAction {
    Stay,
    Close,
    Open(usize),
    Restore(usize),
}

/// The hidden apps panel: the same bottom panel as `Ui::menu`, each row opening the app and its
/// right-hand "Show" putting it back in the grid.
#[inline(never)]
fn hidden_panel(ui: &mut Ui, lang: Lang, hidden: &[String], armed: bool) -> HiddenAction {
    let (surface, track) = (ui.theme.surface, ui.theme.track);
    let (secondary, accent) = (ui.theme.secondary, ui.theme.accent);
    let shown = hidden.len().min(5) as i16;
    let (mut restore, mut opened) = (None, None);
    let mut closed = false;
    ui.overlay(Align::End)
        .width(260)
        .background(surface)
        .radius(16)
        .padding(14, 12)
        .gap(8)
        .show(|ui| {
            ui.text(lang.t("home.hidden_apps_title"))
                .font(Font::SmallStrong)
                .color(secondary);
            ui.column()
                .scroll()
                .gap(8)
                .height(shown * 36 + (shown - 1).max(0) * 8)
                .show(|ui| {
                    for (index, app) in hidden.iter().enumerate() {
                        ui.row().background(track).radius(10).show(|ui| {
                            let open =
                                ui.row()
                                    .focusable()
                                    .radius(10)
                                    .grow(1)
                                    .padding(10, 8)
                                    .show(|ui| {
                                        ui.text(lang.t(app)).font(Font::Body);
                                    });
                            let show = ui.row().focusable().radius(10).padding(10, 8).show(|ui| {
                                ui.text(lang.t("home.show_app"))
                                    .font(Font::BodyStrong)
                                    .color(accent);
                            });
                            if armed && open.clicked {
                                opened = Some(index);
                            } else if armed && show.clicked {
                                restore = Some(index);
                            }
                        });
                    }
                });
            closed = ui.take(Key::Back);
        });
    match (restore, opened) {
        (Some(index), _) => HiddenAction::Restore(index),
        (_, Some(index)) => HiddenAction::Open(index),
        _ if closed => HiddenAction::Close,
        _ => HiddenAction::Stay,
    }
}

#[derive(Clone, Copy)]
enum ToolAction {
    Hide,
    Hidden,
    MoveLeft,
    MoveRight,
    Off,
}

/// The Toolbox panel, the same bottom panel as `Ui::menu`, with Move left and Move right sharing
/// a row. Settings can't be hidden: they are where you turn things back on.
fn tile_panel(
    ui: &mut Ui,
    lang: Lang,
    title: &str,
    identity: &str,
    has_hidden: bool,
) -> (bool, Option<ToolAction>) {
    let (surface, track) = (ui.theme.surface, ui.theme.track);
    let (secondary, mut action, mut back) = (ui.theme.secondary, None, false);
    let movable = !identity.is_empty();
    let can_hide = movable && identity != "apps.settings";
    let above = usize::from(can_hide) + usize::from(has_hidden);
    // First focusable index of each row, top to bottom. The move row has two cells.
    let mut rows = [0usize; 4];
    let mut row_count = 0;
    if can_hide {
        rows[row_count] = 0;
        row_count += 1;
    }
    if has_hidden {
        rows[row_count] = usize::from(can_hide);
        row_count += 1;
    }
    if movable {
        rows[row_count] = above;
        row_count += 1;
    }
    rows[row_count] = above + if movable { 2 } else { 0 };
    row_count += 1;
    // Up and Down step through the single-column rows: the two half-width move cells would
    // otherwise be skipped by the geometric focus search.
    let (mut down, mut up) = (false, false);
    let mut rel = None;
    ui.overlay(Align::End)
        .width(260)
        .background(surface)
        .radius(16)
        .padding(14, 12)
        .gap(8)
        .show(|ui| {
            down = movable && ui.take(Key::Down);
            up = movable && ui.take(Key::Up);
            ui.theme.surface = track;
            ui.text(title).font(Font::SmallStrong).color(secondary);
            ui.column().gap(8).show(|ui| {
                if can_hide {
                    let row = tool_item(ui, lang.t("home.hide_app"));
                    if row.focused {
                        rel = Some(0);
                    }
                    if row.clicked {
                        action = Some(ToolAction::Hide);
                    }
                }
                if has_hidden {
                    let row = tool_item(ui, lang.t("home.hidden_apps"));
                    if row.focused {
                        rel = Some(usize::from(can_hide));
                    }
                    if row.clicked {
                        action = Some(ToolAction::Hidden);
                    }
                }
                if movable {
                    ui.row().gap(8).show(|ui| {
                        let mut cell = |ui: &mut Ui, label: &str, index: usize| {
                            let row = ui
                                .row()
                                .focusable()
                                .background(track)
                                .radius(10)
                                .grow(1)
                                .padding(10, 8)
                                .gap(10)
                                .align(Align::Center)
                                .show(|ui| {
                                    ui.spacer();
                                    ui.text(label);
                                    ui.spacer();
                                });
                            if row.focused {
                                rel = Some(index);
                            }
                            row.clicked
                        };
                        if cell(ui, lang.t("home.move_left"), above) {
                            action = Some(ToolAction::MoveLeft);
                        }
                        if cell(ui, lang.t("home.move_right"), above + 1) {
                            action = Some(ToolAction::MoveRight);
                        }
                    });
                }
                let row = tool_item(ui, lang.t("settings.power_off"));
                if row.focused {
                    rel = Some(above + if movable { 2 } else { 0 });
                }
                if row.clicked {
                    action = Some(ToolAction::Off);
                }
            });
            back = ui.take(Key::Back);
        });
    if let Some(rel) = rel {
        let mut current = 0;
        for (index, &first) in rows[..row_count].iter().enumerate() {
            if rel == first || (movable && first == above && rel == above + 1) {
                current = index;
                break;
            }
        }
        let target = if down {
            current + 1
        } else if up {
            current.checked_sub(1).unwrap_or(0)
        } else {
            current
        };
        if (down || up) && target < row_count && target != current {
            let base = ui.focus - rel;
            ui.set_focus(base + rows[target]);
        }
    }
    (back, action)
}

fn tool_item(ui: &mut Ui, label: &str) -> Response {
    let surface = ui.theme.surface;
    ui.row()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(10)
        .align(Align::Center)
        .show(|ui| {
            ui.text(label);
        })
}

fn main() -> u32 {
    let mut headers = [0; 64];
    let count = librecalc_abi::apps(&mut headers).unwrap_or(0) as usize;
    unsafe extern "C" {
        static __app_header: AppHeader;
    }
    let apps: Vec<&AppHeader> = headers[..count.min(64)]
        .iter()
        .map(|&address| unsafe { &*(address as *const AppHeader) })
        .filter(|&app| !core::ptr::eq(app, &raw const __app_header))
        .collect();
    let mut external = external_apps();
    let mut channel = Channel::default();
    let mut prompt = Prompt::None;
    let mut icons = icon::Icons::new();
    let mut hidden = load(HIDDEN);
    let mut order = load(ORDER);
    let mut menu = Menu::None;
    let mut menu_fresh = false;

    let mut warned = false;
    graphite_ui::run(|ui| {
        let lang = Lang::current();
        let status = librecalc_abi::battery().unwrap_or(100);
        let (percent, charging) = (status & 0xFF, status >> 8 & 1 != 0);
        if charging {
            warned = false;
        } else if percent <= LOW_BATTERY && !warned {
            let why = lang
                .t("home.battery_low_why")
                .replace("{percent}", &alloc::format!("{percent}%"));
            if ui
                .dialog(lang.t("home.battery_low"), &why, &["OK"])
                .0
                .is_some()
            {
                warned = true;
            }
        }
        if matches!(prompt, Prompt::None) {
            let (request, wait) = channel.poll();
            ui.repaint_after(wait);
            match request {
                Some(Request::Install { name, header, slot }) => {
                    prompt = install_prompt(&mut channel, name, header, slot)
                }
                Some(Request::Delete { address }) => {
                    match external.iter().find(|app| app.address() == address) {
                        Some(app) => {
                            prompt = Prompt::Delete {
                                address,
                                name: app.name().into(),
                                usb: true,
                            }
                        }
                        None => channel.answer(install::NOT_FOUND, &[]),
                    }
                }
                Some(Request::Changed) => external = external_apps(),
                None => {}
            }
        }
        show_prompt(ui, lang, &mut channel, &mut prompt, &mut external);
        let surface = ui.theme.surface;
        let mut menu_tile = None;
        let mut shown: Vec<&'static str> = Vec::new();
        ui.status_bar("LibreCalc");
        ui.column().scroll().grow(1).padding(10, 4).show(|ui| {
            if apps.is_empty() && external.is_empty() {
                ui.text(lang.t("home.no_apps"));
            }
            ui.grid(3).gap(8).show(|ui| {
                let mut tiles: Vec<(&'static str, u32, Glyph)> = Vec::new();
                for app in &apps {
                    let icon = app.icon();
                    let (color, icon) =
                        ((icon >> 16) as u16, Icon::ALL.get(icon as usize & 0xFFFF));
                    let icon = *icon.unwrap_or(&Icon::CircleDashed);
                    tiles.push((app.name(), app.address(), Glyph::Icon(color, icon)));
                }
                for &app in &external {
                    let glyph = match icons.get(app.icon()) {
                        Some(image) => Glyph::Image(image),
                        None => Glyph::Icon(EXTERNAL_APP_COLOR, Icon::CircleDashed),
                    };
                    tiles.push((app.name(), app.address(), glyph));
                }
                for i in 1..tiles.len() {
                    let mut j = i;
                    while j > 0 && rank(&order, tiles[j - 1].0) > rank(&order, tiles[j].0) {
                        tiles.swap(j - 1, j);
                        j -= 1;
                    }
                }
                for (name, address, glyph) in tiles {
                    if is_hidden(&hidden, name) {
                        continue;
                    }
                    shown.push(name);
                    let response = tile(ui, surface, glyph, lang.t(name));
                    if response.clicked {
                        let _ = ui.launch(address);
                    } else if response.focused && ui.take(Key::Toolbox) {
                        menu_tile = Some(name);
                    } else if response.focused
                        && ui.take(Key::Backspace)
                        && external.iter().any(|app| app.address() == address)
                    {
                        prompt = Prompt::Delete {
                            address,
                            name: name.into(),
                            usb: false,
                        };
                    }
                }
            });
        });

        if let Some(name) = menu_tile {
            menu = Menu::Tile(name);
        } else if matches!(menu, Menu::None)
            && matches!(prompt, Prompt::None)
            && ui.take(Key::Toolbox)
        {
            menu = Menu::Tile("");
        }
        match core::mem::replace(&mut menu, Menu::None) {
            Menu::None => {}
            Menu::Tile(identity) => {
                let title = if identity.is_empty() {
                    "LibreCalc"
                } else {
                    lang.t(identity)
                };
                let (back, action) = tile_panel(ui, lang, title, identity, !hidden.is_empty());
                match action {
                    Some(ToolAction::Hide) => {
                        hidden.push(String::from(identity));
                        save(HIDDEN, &hidden);
                    }
                    Some(ToolAction::Hidden) => {
                        menu = Menu::Hidden;
                        menu_fresh = true;
                        ui.set_focus(0);
                    }
                    Some(ToolAction::MoveLeft) | Some(ToolAction::MoveRight) => {
                        let left = matches!(action, Some(ToolAction::MoveLeft));
                        if let Some(at) = shown.iter().position(|name| *name == identity) {
                            let target = if left { at.wrapping_sub(1) } else { at + 1 };
                            if target < shown.len() {
                                shown.swap(at, target);
                                order = shown.iter().map(|&name| String::from(name)).collect();
                                save(ORDER, &order);
                            }
                        }
                        menu = Menu::Tile(identity);
                    }
                    Some(ToolAction::Off) => {
                        let _ = librecalc_abi::power_off();
                    }
                    None if !back => menu = Menu::Tile(identity),
                    None => {}
                }
            }
            Menu::Hidden => match hidden_panel(ui, lang, &hidden, {
                if menu_fresh {
                    menu_fresh = ui.pressed(Key::OK) || ui.pressed(Key::EXE);
                }
                !menu_fresh
            }) {
                HiddenAction::Restore(index) => {
                    hidden.remove(index);
                    save(HIDDEN, &hidden);
                    if !hidden.is_empty() {
                        menu = Menu::Hidden;
                    }
                }
                HiddenAction::Open(index) => {
                    let name = hidden[index].as_str();
                    let address = apps
                        .iter()
                        .find(|app| app.name() == name)
                        .map(|app| app.address())
                        .or_else(|| {
                            external
                                .iter()
                                .find(|app| app.name() == name)
                                .map(|app| app.address())
                        });
                    if let Some(address) = address {
                        let _ = librecalc_abi::launch(address);
                    }
                }
                HiddenAction::Stay => menu = Menu::Hidden,
                HiddenAction::Close => {}
            },
        }
    })
}

enum Glyph {
    Icon(u16, Icon),
    Image(&'static [u8]),
}

fn tile(ui: &mut Ui, surface: u16, glyph: Glyph, name: &str) -> Response {
    let tile = ui.column().focusable().background(surface).radius(14);
    let response = tile.padding(0, 12).gap(8).align(Align::Center).show(|ui| {
        match glyph {
            Glyph::Icon(color, icon) => {
                ui.column()
                    .background(color)
                    .radius(12)
                    .padding(8, 8)
                    .show(|ui| {
                        ui.icon(icon).size(24).color(WHITE);
                    });
            }
            Glyph::Image(image) => {
                let size = icon::SIZE as i16;
                ui.image(image, size, size).radius(12);
            }
        }
        ui.text(name).font(Font::BodyStrong);
    });
    response
}

fn external_apps() -> Vec<&'static ExternalAppHeader> {
    let mut headers = [0; 64];
    let count = librecalc_abi::external_apps(&mut headers).unwrap_or(0) as usize;
    headers[..count.min(64)]
        .iter()
        .map(|&address| unsafe { &*(address as *const ExternalAppHeader) })
        .collect()
}

enum Prompt {
    None,
    Install {
        name: String,
        header: [u8; APP_HEADER],
        regions: Vec<(u32, Option<u32>)>,
        firmware: String,
    },
    Erase {
        name: String,
        header: [u8; APP_HEADER],
        firmware: String,
    },
    Delete {
        address: u32,
        name: String,
        usb: bool,
    },
    Erasing {
        title: String,
        left: u32,
        total: u32,
        shown: bool,
        then: Erased,
    },
}

enum Erased {
    Install(install::Progress, u32),
    Delete { usb: bool },
}

fn install_prompt(
    channel: &mut Channel,
    name: String,
    header: [u8; APP_HEADER],
    slot: u8,
) -> Prompt {
    let size = u32::from_le_bytes(header[24..28].try_into().unwrap());
    let mut buffer = [0; 32];
    let firmware = librecalc_abi::slot_b_firmware(&mut buffer)
        .unwrap_or("")
        .into();
    let space = |region| librecalc_abi::external_app_space(region).unwrap_or(0);
    let mut regions: Vec<(u32, Option<u32>)> = [0, 1]
        .into_iter()
        .map(|region| (region, Some(space(region)).filter(|&free| free >= size)))
        .collect();
    regions.sort_by_key(|&(region, free)| (slot != region as u8 + 1, free.is_none()));
    if regions.iter().all(|(_, free)| free.is_none()) {
        channel.answer(install::NO_SPACE, &[]);
        return Prompt::None;
    }
    Prompt::Install {
        name,
        header,
        regions,
        firmware,
    }
}

fn show_prompt(
    ui: &mut Ui,
    lang: Lang,
    channel: &mut Channel,
    prompt: &mut Prompt,
    external: &mut Vec<&'static ExternalAppHeader>,
) {
    let mut next = None;
    match prompt {
        Prompt::None => {}
        Prompt::Install {
            name,
            header,
            regions,
            firmware,
        } => {
            let size = u32::from_le_bytes(header[24..28].try_into().unwrap());
            let title = lang
                .t("home.install_title")
                .replace("{app}", name)
                .replace("{size}", &bytes(size));
            let items: Vec<String> = regions
                .iter()
                .map(|&(region, free)| match (region, free) {
                    (0, Some(free)) => lang.t("home.slot_a").replace("{free}", &bytes(free)),
                    (0, None) => lang.t("home.slot_a_full").into(),
                    (_, Some(_)) if !firmware.is_empty() => {
                        lang.t("home.slot_b_erases").replace("{firmware}", firmware)
                    }
                    (_, Some(free)) => lang.t("home.slot_b").replace("{free}", &bytes(free)),
                    (_, None) => lang.t("home.slot_b_full").into(),
                })
                .collect();
            let items: Vec<&str> = items.iter().map(String::as_str).collect();
            match ui.menu(&title, &items).0 {
                Some(Some(index)) => match regions[index] {
                    (_, None) => {}
                    (1, Some(_)) if !firmware.is_empty() => {
                        let (name, header, firmware) =
                            (core::mem::take(name), *header, core::mem::take(firmware));
                        next = Some(Prompt::Erase {
                            name,
                            header,
                            firmware,
                        });
                    }
                    (region, Some(_)) => {
                        next = Some(start(lang, channel, region, core::mem::take(name), header))
                    }
                },
                Some(None) => {
                    channel.answer(install::CANCELLED, &[]);
                    next = Some(Prompt::None);
                }
                None => {}
            }
        }
        Prompt::Erase {
            name,
            header,
            firmware,
        } => {
            let title = lang.t("home.erase_title").replace("{firmware}", firmware);
            let why = lang.t("home.erase_why");
            match ui
                .dialog(&title, why, &[lang.t("home.cancel"), lang.t("home.erase")])
                .0
            {
                Some(1) => next = Some(start(lang, channel, 1, core::mem::take(name), header)),
                Some(_) => {
                    channel.answer(install::CANCELLED, &[]);
                    next = Some(Prompt::None);
                }
                None => {}
            }
        }
        Prompt::Delete { address, name, usb } => {
            let title = lang.t("home.delete_title").replace("{app}", name);
            let why = lang.t(if *usb {
                "home.delete_why"
            } else {
                "home.delete_lost"
            });
            let usb = *usb;
            let answer = |channel: &mut Channel, status, payload: &[u8]| {
                if usb {
                    channel.answer(status, payload)
                }
            };
            match ui
                .dialog(&title, why, &[lang.t("home.cancel"), lang.t("home.delete")])
                .0
            {
                Some(1) => {
                    let size = external
                        .iter()
                        .find(|app| app.address() == *address)
                        .map_or(0, |app| app.size);
                    next = Some(Prompt::None);
                    match librecalc_abi::external_app_delete(*address) {
                        Ok(()) => {
                            next = Some(Prompt::Erasing {
                                title: lang.t("home.deleting").replace("{app}", name),
                                left: size.div_ceil(BLOCK),
                                total: size.div_ceil(BLOCK),
                                shown: false,
                                then: Erased::Delete { usb },
                            })
                        }
                        Err(librecalc_abi::Error::EBUSY) => answer(channel, install::BUSY, &[]),
                        Err(error) => {
                            answer(channel, install::FAILED, format!("{error:?}").as_bytes())
                        }
                    }
                }
                Some(_) => {
                    answer(channel, install::CANCELLED, &[]);
                    next = Some(Prompt::None);
                }
                None => {}
            }
        }
        Prompt::Erasing {
            title,
            left,
            total,
            shown,
            then,
        } => {
            let percent = u64::from(*total - *left) * 100 / u64::from((*total).max(1));
            ui.dialog(title, &format!("{percent}%"), &[]);
            ui.repaint_after(0);
            // Erases after this frame showed the progress, as a block erase blocks the screen.
            if core::mem::replace(shown, true) {
                *left = librecalc_abi::external_app_erase().unwrap_or(0);
            }
            if *left == 0 && *shown {
                match core::mem::replace(then, Erased::Delete { usb: false }) {
                    Erased::Install(progress, address) => {
                        channel.answer(install::OK, &address.to_le_bytes());
                        channel.progress = Some(progress);
                    }
                    Erased::Delete { usb } => {
                        if usb {
                            channel.answer(install::OK, &[]);
                        }
                        *external = external_apps();
                    }
                }
                next = Some(Prompt::None);
            }
        }
    }
    if let Some(next) = next {
        *prompt = next;
    }
    if let Some(progress) = &channel.progress {
        let title = lang.t("home.installing").replace("{app}", &progress.name);
        let percent = u64::from(progress.written) * 100 / u64::from(progress.size.max(1));
        if ui
            .dialog(&title, &format!("{percent}%"), &[lang.t("home.cancel")])
            .0
            .is_some()
        {
            channel.progress = None;
        }
    }
}

fn start(
    lang: Lang,
    channel: &mut Channel,
    region: u32,
    name: String,
    header: &[u8; APP_HEADER],
) -> Prompt {
    match librecalc_abi::external_app_install(region, header) {
        Ok(address) => {
            let size = u32::from_le_bytes(header[24..28].try_into().unwrap());
            return Prompt::Erasing {
                title: lang.t("home.preparing").replace("{app}", &name),
                left: size.div_ceil(BLOCK),
                total: size.div_ceil(BLOCK),
                shown: false,
                then: Erased::Install(
                    install::Progress {
                        name,
                        written: APP_HEADER as u32,
                        size,
                    },
                    address,
                ),
            };
        }
        Err(librecalc_abi::Error::ENOSPC) => channel.answer(install::NO_SPACE, &[]),
        Err(error) => channel.answer(install::FAILED, format!("{error:?}").as_bytes()),
    }
    Prompt::None
}

fn bytes(size: u32) -> String {
    const MIB: u32 = 1024 * 1024;
    if size >= MIB {
        let tenths = u64::from(size) * 10 / u64::from(MIB);
        format!("{}.{} MiB", tenths / 10, tenths % 10)
    } else {
        format!("{} KiB", size.div_ceil(1024))
    }
}
