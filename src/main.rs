#![windows_subsystem = "windows"]
#![cfg_attr(all(panic = "abort", not(test)), no_std, no_main)]
//! All Win32 handles and callbacks live on the window's thread. The arithmetic,
//! commands and layout are independent of the windowing system.
extern crate alloc;
mod paint;
#[cfg(all(panic = "abort", not(test)))]
mod runtime;
use alloc::{
    string::{String, ToString},
    vec,
    vec::Vec,
};
use asm_calculator::{
    model::{id::*, Effect, Model, CODES},
    view::{Font, Ink as C, Kind as K, Node, Scene, HEIGHT, R, WIDTH},
};
use core::{
    cell::{Cell, RefCell},
    mem::size_of,
    ptr::{null, null_mut},
};
use paint::{px, rect, utf16, Paint};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
        System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*},
        UI::{
            Controls::*,
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};

const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
const MAX_ID: usize = 256;
const BAR_TIMER: usize = 1;
const REFOCUS: u32 = WM_APP + 1;
const CF_UNICODE: u32 = 13;

// Controls retain ordinary Win32 semantics; a paint layer gives BUTTON,
// STATIC, and the closed combo fields the same appearance in both themes.
struct Desktop {
    hwnd: HWND,
    tooltip: HWND,
    model: RefCell<Model>,
    scene: RefCell<Scene>,
    paint: RefCell<Paint>,
    children: [Cell<HWND>; MAX_ID],
    tips: RefCell<Vec<Vec<u16>>>,
    notice: RefCell<String>,
    busy: Cell<bool>,
    hover: Cell<u16>,
    down: Cell<u16>,
    keyboard: Cell<bool>,
}

fn control_text(n: &Node) -> Vec<u16> {
    if (BIT..=LAST_BIT).contains(&n.id) {
        utf16(&["Bit ", &(n.id - BIT).to_string(), ", value ", &n.text].concat())
    } else {
        utf16(n.name())
    }
}

unsafe fn window_text(h: HWND) -> String {
    let mut buf = vec![0u16; GetWindowTextLengthW(h) as usize + 1];
    let len = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..len as usize])
}

unsafe fn copy_text(owner: HWND, text: &str) -> bool {
    let s = utf16(text);
    let mem = GlobalAlloc(GMEM_MOVEABLE, s.len() * 2);
    if mem.is_null() {
        return false;
    }
    let dest = GlobalLock(mem);
    if dest.is_null() {
        GlobalFree(mem);
        return false;
    }
    core::ptr::copy_nonoverlapping(s.as_ptr(), dest.cast(), s.len());
    GlobalUnlock(mem);
    if OpenClipboard(owner) == 0 {
        GlobalFree(mem);
        return false;
    }
    let ok = EmptyClipboard() != 0 && !SetClipboardData(CF_UNICODE, mem).is_null();
    CloseClipboard();
    if !ok {
        GlobalFree(mem);
    }
    ok
}

// The frame always uses the monitor's real DPI. The content can shrink on
// small work areas without clipping the bottom row behind the caption.
unsafe fn window_size(dpi: i32, area: RECT) -> (i32, i32, i32) {
    let mut frame = RECT::default();
    AdjustWindowRectExForDpi(&mut frame, STYLE, 0, 0, dpi as u32);
    let dx = frame.right - frame.left;
    let dy = frame.bottom - frame.top;
    let scale = dpi
        .min((area.right - area.left - dx - 12) * 96 / WIDTH)
        .min((area.bottom - area.top - dy - 12) * 96 / HEIGHT)
        .max(48);
    (scale, px(WIDTH, scale) + dx, px(HEIGHT, scale) + dy)
}
fn is_field(id: u16) -> bool {
    matches!(id, A | B | COUNT | FIELD..=LAST_FIELD)
}
fn is_combo(id: u16) -> bool {
    matches!(id, BASE | COND)
}

impl Desktop {
    unsafe fn new(hwnd: HWND, dpi: i32) -> Self {
        let tooltip = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            TOOLTIPS_CLASSW,
            null(),
            WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
            0,
            0,
            0,
            0,
            hwnd,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        SendMessageW(tooltip, TTM_SETMAXTIPWIDTH, 0, px(410, dpi) as isize);
        Self {
            hwnd,
            tooltip,
            model: RefCell::new(Model::default()),
            scene: RefCell::new(Scene::default()),
            paint: RefCell::new(Paint::new(hwnd, dpi)),
            children: core::array::from_fn(|_| Cell::new(null_mut())),
            tips: RefCell::new(vec![Vec::new(); MAX_ID]),
            notice: RefCell::new(String::new()),
            busy: Cell::new(false),
            hover: Cell::new(0),
            down: Cell::new(0),
            keyboard: Cell::new(false),
        }
    }
    fn child(&self, id: u16) -> HWND {
        self.children
            .get(id as usize)
            .map(Cell::get)
            .unwrap_or(null_mut())
    }
    unsafe fn focused(&self) -> u16 {
        let h = GetFocus();
        if h.is_null() || GetParent(h) != self.hwnd {
            0
        } else {
            GetDlgCtrlID(h) as u16
        }
    }
    unsafe fn focus(&self, id: u16) {
        let h = self.child(id);
        if !h.is_null() && IsWindowEnabled(h) != 0 {
            SetFocus(h);
            if is_field(id) {
                SendMessageW(h, EM_SETSEL, 0, -1);
            }
        }
    }
    unsafe fn tooltip(&self, h: HWND, n: &Node) {
        let mut tips = self.tips.borrow_mut();
        let record = &mut tips[n.id as usize];
        if n.tip.is_empty() && record.is_empty() {
            return;
        }
        let msg = if record.is_empty() {
            TTM_ADDTOOLW
        } else if n.tip.is_empty() {
            TTM_DELTOOLW
        } else {
            TTM_UPDATETIPTEXTW
        };
        let mut text = utf16(&n.tip);
        let mut t = TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32,
            uFlags: TTF_SUBCLASS | TTF_IDISHWND,
            hwnd: self.hwnd,
            uId: h as usize,
            lpszText: text.as_mut_ptr(),
            ..Default::default()
        };
        SendMessageW(self.tooltip, msg, 0, (&mut t as *mut TTTOOLINFOW) as isize);
        if n.tip.is_empty() {
            record.clear()
        } else {
            *record = text
        }
    }
    unsafe fn create(&self, n: &Node) -> HWND {
        let (class, flags) = match n.kind {
            K::Edit => (w!("EDIT"), WS_TABSTOP | ES_AUTOHSCROLL as u32),
            K::Check => (w!("BUTTON"), WS_TABSTOP | BS_AUTOCHECKBOX as u32),
            K::Status => (w!("STATIC"), 13 | 0x100), // SS_OWNERDRAW | SS_NOTIFY
            K::Combo => (
                w!("COMBOBOX"),
                WS_TABSTOP
                    | WS_VSCROLL
                    | (CBS_DROPDOWNLIST
                        | CBS_HASSTRINGS
                        | CBS_OWNERDRAWFIXED
                        | CBS_NOINTEGRALHEIGHT) as u32,
            ),
            _ => (w!("BUTTON"), WS_TABSTOP | BS_OWNERDRAW as u32),
        };
        let h = CreateWindowExW(
            0,
            class,
            control_text(n).as_ptr(),
            WS_CHILD | flags,
            0,
            0,
            1,
            1,
            self.hwnd,
            n.id as usize as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
        if h.is_null() {
            return h;
        }
        self.children[n.id as usize].set(h);
        // The parent owns each child. Its UI state remains pinned until all
        // children have received WM_NCDESTROY on the same thread.
        SetWindowSubclass(
            h,
            Some(child_proc),
            n.id as usize,
            self as *const Desktop as usize,
        );
        if n.kind == K::Edit {
            SendMessageW(h, EM_SETLIMITTEXT, 1100, 0);
            SendMessageW(
                h,
                EM_SETMARGINS,
                (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize,
                0,
            );
        }
        if n.kind == K::Combo {
            let add = |s: &str| SendMessageW(h, CB_ADDSTRING, 0, utf16(s).as_ptr() as isize);
            if n.id == BASE {
                for i in 2..=36 {
                    add(&i.to_string());
                }
            } else {
                for code in CODES {
                    add(code);
                }
            }
        }
        h
    }
    unsafe fn render(&self) {
        let focus = self.focused();
        let focus = if self.keyboard.get() || is_field(focus) {
            focus
        } else {
            0
        };
        self.paint.borrow().draw(
            &self.scene.borrow(),
            focus,
            self.hover.get(),
            self.down.get(),
        );
    }
    unsafe fn refresh(&self, force: bool) {
        if self.busy.replace(true) {
            return;
        }
        let light = self.model.borrow().light;
        let recolor = self.paint.borrow().light != light || force;
        if recolor {
            self.paint.borrow_mut().light = light;
            let on = (!light) as i32;
            DwmSetWindowAttribute(self.hwnd, 20, (&on as *const i32).cast(), 4);
            SetWindowTheme(
                self.tooltip,
                if light {
                    w!("Explorer")
                } else {
                    w!("DarkMode_Explorer")
                },
                null(),
            );
        }
        let next = Scene::new(&self.model.borrow(), &self.notice.borrow());
        let focused = self.focused();
        let needs_focus = focused != 0 && !next.get(focused).is_some_and(|n| n.enabled);
        let prev = self.scene.replace(next);
        let scene = self.scene.borrow();
        let p = self.paint.borrow();
        let mut existing = [false; MAX_ID];
        for n in &scene.nodes {
            existing[n.id as usize] = true;
        }
        for n in &prev.nodes {
            if n.id != 0 && !existing[n.id as usize] {
                let h = self.child(n.id);
                if !h.is_null() {
                    ShowWindow(h, SW_HIDE);
                }
                if self.hover.get() == n.id {
                    self.hover.set(0)
                }
                if self.down.get() == n.id {
                    self.down.set(0)
                }
            }
        }
        self.render();
        for n in &scene.nodes {
            if n.id == 0 {
                continue;
            }
            let old = prev.get(n.id);
            if !recolor && old == Some(n) {
                continue;
            }
            let mut h = self.child(n.id);
            if h.is_null() {
                h = self.create(n)
            }
            if h.is_null() {
                continue;
            }
            let moved = force || old.is_none_or(|o| o.rect != n.rect || o.font != n.font);
            if moved {
                let r = p.pos(n);
                SendMessageW(h, WM_SETFONT, p.font(n.font) as usize, 0);
                if n.kind == K::Combo {
                    SendMessageW(
                        h,
                        CB_SETITEMHEIGHT,
                        usize::MAX,
                        (r.bottom - r.top - 6).max(10) as isize,
                    );
                    SendMessageW(h, CB_SETITEMHEIGHT, 0, px(21, p.dpi) as isize);
                    SendMessageW(h, CB_SETDROPPEDWIDTH, px(80, p.dpi) as usize, 0);
                }
                let extra = if n.kind == K::Combo {
                    px(225, p.dpi)
                } else {
                    0
                };
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top + extra,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW,
                );
            }
            if n.kind == K::Combo {
                let i = if n.id == BASE {
                    self.model.borrow().radix - 2
                } else {
                    u32::from(self.model.borrow().condition)
                };
                if SendMessageW(h, CB_GETCURSEL, 0, 0) != i as isize {
                    SendMessageW(h, CB_SETCURSEL, i as usize, 0);
                }
            } else if old.is_none_or(|o| o.name() != n.name())
                && (n.kind != K::Edit || window_text(h) != n.text)
            {
                SetWindowTextW(h, control_text(n).as_ptr());
            }
            if n.kind == K::Check {
                SendMessageW(h, BM_SETCHECK, n.active as usize, 0);
            }
            if old.is_none_or(|o| o.enabled != n.enabled) {
                EnableWindow(h, n.enabled as i32);
            }
            if old.is_none_or(|o| o.tip != n.tip) {
                self.tooltip(h, n);
            }
            if old.is_none() {
                ShowWindow(h, SW_SHOWNOACTIVATE);
            }
            InvalidateRect(h, null(), 0);
        }
        InvalidateRect(self.hwnd, null(), 0);
        self.busy.set(false);
        if needs_focus {
            let fallback = if self.model.borrow().converter {
                FIELD
            } else {
                A
            };
            self.focus(fallback);
        }
    }
    unsafe fn hit_edit(&self) -> Option<u16> {
        let mut point = POINT::default();
        if GetCursorPos(&mut point) == 0 || ScreenToClient(self.hwnd, &mut point) == 0 {
            return None;
        }
        let dpi = self.paint.borrow().dpi;
        self.scene
            .borrow()
            .nodes
            .iter()
            .find(|n| n.kind == K::Edit && n.enabled && PtInRect(&rect(n.rect, dpi), point) != 0)
            .map(|n| n.id)
    }
    unsafe fn pointer(&self, hover: u16, press: u16) {
        let a = self.hover.replace(hover);
        let b = self.down.replace(press);
        if self.busy.get() || (a, b) == (hover, press) {
            return;
        }
        self.render();
        if is_field(hover) || is_field(a) {
            InvalidateRect(self.hwnd, null(), 0);
        }
        for id in [a, b, hover, press] {
            let child = self.child(id);
            if !child.is_null() {
                InvalidateRect(child, null(), 0);
            }
        }
    }
    unsafe fn say(&self, s: &str) {
        *self.notice.borrow_mut() = s.into();
        SetTimer(self.hwnd, BAR_TIMER, 1700, None);
    }
    unsafe fn run(&self, id: u16) {
        if self.busy.get() {
            return;
        }
        let action = self.model.borrow_mut().act(id);
        match action {
            Effect::Pin => {
                let pin = self.model.borrow().pinned;
                SetWindowPos(
                    self.hwnd,
                    if pin { HWND_TOPMOST } else { HWND_NOTOPMOST },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                self.say(if pin { "Always on top" } else { "Unpinned" });
            }
            Effect::Help => {
                self.help();
                return;
            }
            Effect::Copy(ref s) => {
                self.say(if copy_text(self.hwnd, s) {
                    "Copied"
                } else {
                    "Clipboard busy"
                });
            }
            Effect::Notice(s) => self.say(s),
            _ => {
                self.notice.borrow_mut().clear();
            }
        }
        self.refresh(false);
        if let Effect::Focus(target) = action {
            self.focus(target);
        }
    }
    unsafe fn help(&self) {
        let area = if self.model.borrow().arm {
            "ARM\nA64 uses X registers at 64 bits or W registers at 32 bits. At 32 bits select A32 for ARM-state R registers. B supplies the shift count. A32 reads its low byte and A64 reads its low 5 or 6 bits.\n\nSet input N, Z, C and V independently. ADD preserves them. ADDS updates all four. After subtraction, C = 1 means no borrow. Conditional select tests input flags. Branches use output flags."
        } else {
            "x86\nCF in supplies carry or borrow. AF in is for DAA and DAS. B is the count or bit index, except for double shifts, which use the decimal Count field. CMP and TEST display temporary results. MUL and IMUL show the upper product. DIV and IDIV extend A automatically."
        };
        let info = ["Calculator\nSelect HEX or DEC and enter operands. Click a result to copy. The 32-bit view hides the upper half of each word. Switching back restores unedited values and zero-extends edits.\n\n", area, "\n\nConverter\nEdit any row or toggle a bit. LE and BE control the byte and ASCII views. BSWAP reverses the value's bytes. Float and Double use IEEE 754. Use hex to preserve NaN bits. Enter formats a field and Esc restores an invalid input.\n\nCtrl+1   Calculator      Ctrl+2   Converter\nCtrl+3   32-bit             Ctrl+6   64-bit\nCtrl+I    x86 / ARM       Ctrl+E   Byte order\nCtrl+W  Swap A / B      Ctrl+Shift+C   Copy hex"].concat();
        MessageBoxW(
            self.hwnd,
            utf16(&info).as_ptr(),
            w!("ASM Calculator  ·  Quick help"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
    unsafe fn command(&self, wp: usize, lp: isize) {
        let id = wp as u16;
        let notification = (wp >> 16) as u32;
        let h = lp as HWND;
        if h.is_null() || self.child(id) != h || self.busy.get() {
            return;
        }
        if is_field(id) {
            if notification == EN_CHANGE {
                let s = window_text(h);
                self.model.borrow_mut().edit(id, s);
                self.refresh(false);
            } else if notification == EN_SETFOCUS {
                PostMessageW(self.hwnd, REFOCUS, id as usize, 0);
            }
        } else if is_combo(id) {
            if notification == CBN_SELCHANGE {
                let index = SendMessageW(h, CB_GETCURSEL, 0, 0);
                if index >= 0 {
                    self.model.borrow_mut().choose(id, index as u32);
                    self.refresh(false);
                }
            }
        } else if notification == BN_CLICKED {
            let allowed = self
                .scene
                .borrow()
                .get(id)
                .is_some_and(|n| n.enabled && n.kind != K::Status);
            if allowed {
                self.run(id)
            }
        }
    }
    unsafe fn draw_item(&self, item: &DRAWITEMSTRUCT) {
        let id = item.CtlID as u16;
        let p = self.paint.borrow();
        if item.CtlType == ODT_COMBOBOX && item.itemState & ODS_COMBOBOXEDIT == 0 {
            if item.itemID == u32::MAX {
                return;
            }
            let selected = item.itemState & ODS_SELECTED != 0;
            let dc = item.hDC;
            let s = if id == BASE {
                (item.itemID + 2).to_string()
            } else {
                CODES.get(item.itemID as usize).unwrap_or(&"").to_string()
            };
            let mut r = item.rcItem;
            SetDCBrushColor(dc, p.rgb(if selected { C::Tint } else { C::Inset }));
            FillRect(dc, &r, GetStockObject(DC_BRUSH));
            r.left += px(6, p.dpi);
            p.text(
                dc,
                r,
                &s,
                Font::Label,
                if selected { C::Accent } else { C::Text },
                false,
            );
        } else if let Some(n) = self.scene.borrow().get(id) {
            p.blit(item.hDC, p.pos(n));
        }
    }
    unsafe fn field_color(&self, dc: HDC, h: HWND) -> isize {
        let id = GetDlgCtrlID(h) as u16;
        let p = self.paint.borrow();
        let ink = self.scene.borrow().get(id).map_or(C::Text, |n| {
            if n.invalid {
                C::Error
            } else if !n.enabled {
                C::Muted
            } else {
                n.ink
            }
        });
        SetTextColor(dc, p.rgb(ink));
        SetBkColor(dc, p.rgb(C::Inset));
        p.brush() as isize
    }
    unsafe fn repaint_focus(&self, h: HWND) {
        if !self.busy.get() {
            self.render();
            InvalidateRect(self.hwnd, null(), 0);
            InvalidateRect(h, null(), 0);
        }
    }
    unsafe fn keyboard(&self, msg: &MSG) -> bool {
        if msg.message != WM_KEYDOWN {
            return false;
        }
        let key = msg.wParam as u16;
        let focused = self.focused();
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        let shift = GetKeyState(VK_SHIFT as i32) < 0;
        let field = is_field(focused);
        if is_combo(focused)
            && SendMessageW(msg.hwnd, CB_GETDROPPEDSTATE, 0, 0) != 0
            && matches!(key, VK_ESCAPE | VK_RETURN | VK_UP | VK_DOWN)
        {
            return false;
        }
        self.keyboard.set(true);
        if key == VK_F1 {
            self.run(HELP);
            return true;
        }
        if ctrl {
            if shift && key == VK_C {
                let item = if self.model.borrow().converter {
                    ROW_COPY
                } else {
                    COPY
                };
                self.run(item);
                return true;
            }
            let action = match key {
                VK_1 | VK_NUMPAD1 => CALC,
                VK_2 | VK_NUMPAD2 => CONV,
                VK_3 | VK_NUMPAD3 => W32,
                VK_6 | VK_NUMPAD6 => W64,
                VK_I => {
                    if self.model.borrow().arm {
                        X86
                    } else {
                        ARM
                    }
                }
                VK_E => {
                    if self.model.borrow().be {
                        LE
                    } else {
                        BE
                    }
                }
                VK_W if !self.model.borrow().converter => SWAP,
                VK_A if field => {
                    SendMessageW(msg.hwnd, EM_SETSEL, 0, -1);
                    return true;
                }
                _ => return false,
            };
            self.run(action);
            return true;
        }
        if key == VK_ESCAPE
            && self.model.borrow().converter
            && self.model.borrow().invalid.is_some()
        {
            self.model.borrow_mut().normalize_field(true);
            self.refresh(false);
            self.focus(focused);
            return true;
        }
        if key == VK_TAB {
            let ids: Vec<u16> = self
                .scene
                .borrow()
                .nodes
                .iter()
                .filter(|n| n.id != 0 && n.kind != K::Status && n.enabled)
                .map(|n| n.id)
                .collect();
            let i = ids
                .iter()
                .position(|&id| id == focused)
                .unwrap_or(ids.len() - 1);
            let next = if shift {
                (i + ids.len() - 1) % ids.len()
            } else {
                (i + 1) % ids.len()
            };
            self.focus(ids[next]);
            return true;
        }
        if key == VK_RETURN {
            if field {
                if self.model.borrow().converter {
                    if self.model.borrow().invalid.is_none() {
                        self.model.borrow_mut().normalize_field(false);
                        self.refresh(false);
                        self.focus(focused);
                    }
                } else {
                    let next = if focused == A && !self.model.borrow().unary() {
                        B
                    } else {
                        A
                    };
                    self.focus(next);
                }
                return true;
            }
            if is_combo(focused) {
                SendMessageW(msg.hwnd, CB_SHOWDROPDOWN, 1, 0);
                return true;
            }
            if focused != 0 {
                SendMessageW(msg.hwnd, BM_CLICK, 0, 0);
                return true;
            }
        }
        false
    }
    unsafe fn change_dpi(&self, dpi: i32, bounds: RECT) {
        let monitor = MonitorFromRect(&bounds, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let (dpi, w, h) = window_size(dpi, info.rcWork);
        // Hidden controls are reused. Detach the old fonts before dropping the surface.
        for cell in &self.children {
            let h = cell.get();
            if !h.is_null() {
                SendMessageW(h, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as usize, 0);
            }
        }
        let _old = self.paint.replace(Paint::new(self.hwnd, dpi));
        SetWindowPos(
            self.hwnd,
            null_mut(),
            bounds.left.min(info.rcWork.right - w).max(info.rcWork.left),
            bounds.top.min(info.rcWork.bottom - h).max(info.rcWork.top),
            w,
            h,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
        SendMessageW(self.tooltip, TTM_SETMAXTIPWIDTH, 0, px(410, dpi) as isize);
        self.refresh(true);
    }
}
unsafe extern "system" fn child_proc(
    h: HWND,
    msg: u32,
    wp: usize,
    lp: isize,
    sub: usize,
    data: usize,
) -> isize {
    let id = sub as u16;
    // SAFETY: the reference is registered by Desktop::create and never escapes
    // this callback. Nested UI messages share the immutable Desktop reference.
    let ui = &*(data as *const Desktop);
    let handled = (|| -> Option<isize> {
        match msg {
            WM_MOUSEMOVE if ui.hover.get() != id => {
                let mut tracker = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tracker);
                ui.pointer(id, ui.down.get());
            }
            WM_MOUSELEAVE if ui.hover.get() == id => ui.pointer(0, ui.down.get()),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                ui.keyboard.set(false);
                if !is_field(id) {
                    ui.pointer(ui.hover.get(), id)
                }
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED | WM_CANCELMODE => ui.pointer(ui.hover.get(), 0),
            WM_SETCURSOR
                if !is_field(id)
                    && ui
                        .scene
                        .borrow()
                        .get(id)
                        .is_some_and(|n| n.kind != K::Status && n.enabled) =>
            {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                return Some(1);
            }
            WM_ERASEBKGND if !is_field(id) => return Some(1),
            WM_PAINT | WM_PRINTCLIENT => {
                let custom = (!is_field(id))
                    || (id == FIELD + 3 && GetFocus() != h && ui.model.borrow().invalid != Some(3));
                if custom {
                    let mut ps = PAINTSTRUCT::default();
                    let dc = if msg == WM_PAINT {
                        BeginPaint(h, &mut ps)
                    } else {
                        wp as HDC
                    };
                    if let Some(n) = ui.scene.borrow().get(id) {
                        let p = ui.paint.borrow();
                        p.blit(dc, p.pos(n));
                    }
                    if msg == WM_PAINT {
                        EndPaint(h, &ps);
                    }
                    return Some(0);
                }
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(h, Some(child_proc), sub);
            }
            _ => {}
        }
        None
    })();
    if let Some(v) = handled {
        return v;
    }
    let ret = DefSubclassProc(h, msg, wp, lp);
    if matches!(msg, WM_SETFOCUS | WM_KILLFOCUS) {
        ui.repaint_focus(h);
    }
    ret
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    // Before the window is initialized, let Windows handle creation messages.
    let ui = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Desktop;
    if ui.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let ui = &*ui;
    let out = (|| -> Option<isize> {
        match msg {
            WM_LBUTTONDOWN => {
                if let Some(edit) = ui.hit_edit() {
                    ui.focus(edit);
                    return Some(0);
                }
            }
            WM_SETCURSOR if wp as HWND == hwnd && ui.hit_edit().is_some() => {
                SetCursor(LoadCursorW(null_mut(), IDC_IBEAM));
                return Some(1);
            }
            WM_ERASEBKGND => return Some(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                ui.paint.borrow().restore(dc, ps.rcPaint);
                EndPaint(hwnd, &ps);
                return Some(0);
            }
            WM_PRINTCLIENT => {
                let p = ui.paint.borrow();
                p.restore(wp as HDC, rect(R(0, 0, WIDTH, HEIGHT), p.dpi));
                return Some(0);
            }
            WM_COMMAND => {
                ui.command(wp, lp);
                return Some(0);
            }
            WM_DRAWITEM if lp != 0 => {
                ui.draw_item(&*(lp as *const DRAWITEMSTRUCT));
                return Some(1);
            }
            WM_MEASUREITEM if lp != 0 => {
                let item = &mut *(lp as *mut MEASUREITEMSTRUCT);
                item.itemHeight = px(21, ui.paint.borrow().dpi) as u32;
                return Some(1);
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX => {
                return Some(ui.field_color(wp as HDC, lp as HWND))
            }
            WM_DPICHANGED if lp != 0 => {
                ui.change_dpi((wp & 65535) as i32, *(lp as *const RECT));
                return Some(0);
            }
            WM_TIMER if wp == BAR_TIMER => {
                KillTimer(hwnd, BAR_TIMER);
                ui.notice.borrow_mut().clear();
                ui.refresh(false);
                return Some(0);
            }
            REFOCUS => {
                if ui.focused() == wp as u16 && is_field(wp as u16) {
                    SendMessageW(ui.child(wp as u16), EM_SETSEL, 0, -1);
                }
                return Some(0);
            }
            _ => {}
        }
        None
    })();
    out.unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp))
}

#[cfg(not(panic = "abort"))]
fn main() {
    run_window();
}

fn run_window() {
    unsafe {
        let instance = GetModuleHandleW(null());
        let init = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_WIN95_CLASSES | ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&init);
        let class = w!("AsmCalculator.Desktop");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(main_proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(instance, 1usize as _),
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let mut area = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        let (dpi, w, h) = window_size(GetDpiForSystem() as i32, area);
        let win = CreateWindowExW(
            0,
            class,
            w!("ASM Calculator"),
            STYLE,
            (area.left + area.right - w) / 2,
            (area.top + area.bottom - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if win.is_null() {
            return;
        }
        // Win32 stores a non-owning pointer for this window's lifetime.
        let ui = core::pin::pin!(Desktop::new(win, dpi));
        let ui: &Desktop = &ui;
        SetWindowLongPtrW(win, GWLP_USERDATA, ui as *const Desktop as isize);
        ui.refresh(true);
        ShowWindow(win, SW_SHOWNORMAL);
        UpdateWindow(win);
        ui.focus(A);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN && ui.keyboard(&msg) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Also tear down the window if GetMessage reports an error.
        if IsWindow(win) != 0 {
            DestroyWindow(win);
        }
    }
}
