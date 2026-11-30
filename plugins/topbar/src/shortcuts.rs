use super::*;
use i18n::shortcuts::{Action, Chord, overlap};
use std::sync::atomic::AtomicU32;

static SEARCH_CHORD: AtomicU32 = AtomicU32::new(0);
static SWITCH_CHORD: AtomicU32 = AtomicU32::new(0x109);
thread_local! { static EDIT: Cell<Option<(Action, u32)>> = const { Cell::new(None) }; }

fn packed(c: Chord) -> u32 {
    c.mods << 8 | c.key
}

pub fn load() {
    SEARCH_CHORD.store(packed(Action::Search.read()), Relaxed);
    SWITCH_CHORD.store(packed(Action::Switch.read()), Relaxed);
}

pub fn uses_key(key: u32) -> bool {
    key == SEARCH_CHORD.load(Relaxed) & 0xff || key == SWITCH_CHORD.load(Relaxed) & 0xff
}

pub fn is_search(key: u32, mods: u32) -> bool {
    SEARCH_CHORD.load(Relaxed) == packed(Chord { key, mods })
}

pub fn is_switch(key: u32, mods: u32) -> bool {
    SWITCH_CHORD.load(Relaxed) == packed(Chord { mods: mods & !MOD_SHIFT, key })
}

pub fn ends_switch(key: u16) -> bool {
    let mods = SWITCH_CHORD.load(Relaxed) >> 8;
    (mods & MOD_ALT != 0 && matches!(key, VK_LMENU | VK_RMENU | VK_MENU))
        || (mods & MOD_CONTROL != 0 && matches!(key, VK_LCONTROL | VK_RCONTROL | VK_CONTROL))
}

fn icon_file() -> PathBuf {
    appdata_file("alttab-icons-only.txt")
}

pub fn icons_only() -> bool {
    std::fs::read_to_string(icon_file()).is_ok_and(|s| s.trim() == "1")
}

pub unsafe fn set_icons(on: bool) {
    let path = icon_file();
    if let Err(e) =
        std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(path, if on { "1" } else { "0" }))
    {
        error(&e.to_string());
    }
}

pub(super) unsafe fn error(message: &str) {
    MessageBoxW(
        BAR.load(Relaxed) as HWND,
        wide(message).as_ptr(),
        wide("WinRust").as_ptr(),
        MB_ICONWARNING,
    );
}

fn name(action: Action) -> &'static str {
    match action {
        Action::Search => {
            t!("Быстрый поиск", "Quick search", ja: "クイック検索", pt: "Pesquisa rápida", zh: "快速搜索")
        }
        Action::Switch => {
            t!("Переключение окон", "Window switcher", ja: "ウィンドウ切替", pt: "Alternar janelas", zh: "窗口切换")
        }
    }
}

pub fn title() -> &'static str {
    t!("Сочетания клавиш", "Keyboard shortcuts", ja: "キーボードショートカット", pt: "Atalhos de teclado", zh: "键盘快捷键")
}

pub unsafe fn page() {
    let mut items = vec![back()];
    for action in [Action::Search, Action::Switch] {
        items.push(fly::MItem::new(name(action)).hint(action.read().label()));
    }
    gear_page("\u{E765}", title(), "", items, |i| match i {
        1 => modifiers(Action::Search),
        2 => modifiers(Action::Switch),
        _ => style_menu(),
    });
}

unsafe fn modifiers(action: Action) {
    const MODS: [(u32, &str); 6] = [
        (1, "Alt"),
        (2, "Ctrl"),
        (3, "Ctrl+Alt"),
        (5, "Alt+Shift"),
        (6, "Ctrl+Shift"),
        (7, "Ctrl+Alt+Shift"),
    ];
    let mut items = vec![back()];
    let choices = if action == Action::Switch { &MODS[..3] } else { &MODS[..] };
    let current = action.read().mods;
    for &(m, label) in choices {
        items.push(fly::MItem::new(label).on(m == current));
    }
    gear_page(
        "\u{E765}",
        name(action),
        t!("Выберите модификатор", "Choose modifiers", ja: "修飾キーを選択", pt: "Escolha os modificadores", zh: "选择修饰键"),
        items,
        move |i| {
            if i == 0 {
                page();
            } else if let Some((m, _)) = choices.get(i - 1) {
                listen(action, *m);
            }
        },
    );
}

unsafe fn listen(action: Action, mods: u32) {
    let hint = t!("Нажмите клавишу без модификатора", "Press the key by itself", ja: "キーを単独で押す", pt: "Pressione apenas a tecla", zh: "单独按下按键");
    let keys = fly::MItem::head("A–Z · 0–9 · F1–F11 · Space · Tab");
    let prefix = Chord { mods, key: 32 }.label();
    let prompt = format!("{} …", prefix.trim_end_matches("Space"));
    gear_page("\u{E765}", &prompt, hint, vec![back(), keys], |_| page());
    EDIT.set(Some((action, mods)));
}

pub fn end_edit() {
    EDIT.set(None);
}

pub unsafe fn key_pressed(key: u32) -> bool {
    let Some((action, mods)) = EDIT.get() else { return false };
    if key == VK_ESCAPE as u32 {
        page();
        return true;
    }
    let c = Chord { key, mods };
    if !action.allows(c) {
        return true;
    }
    let (search, switcher) = match action {
        Action::Search => (c, Action::Switch.read()),
        Action::Switch => (Action::Search.read(), c),
    };
    let same = c == action.read();
    let native_switcher = action == Action::Switch && c == action.default_chord();
    let probe = !same && !native_switcher;
    let bar = BAR.load(Relaxed) as HWND;
    let taken = overlap(search, switcher) || (probe && RegisterHotKey(bar, 98, mods | MOD_NOREPEAT, key) == 0);
    if taken {
        error(
            t!("Сочетание уже занято", "That shortcut is already in use.", ja: "使用中のショートカットです", pt: "Esse atalho já está em uso.", zh: "快捷键已被占用"),
        );
    } else {
        if probe {
            UnregisterHotKey(bar, 98);
        }
        if let Err(e) = action.save(c) {
            error(&e.to_string());
        }
        load();
        PostMessageW(HWND_BROADCAST, i18n::style::msg(), 0, 0);
    }
    page();
    true
}
