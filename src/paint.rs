//! GDI renderer. A reusable backing bitmap holds one frame. All selected GDI
//! objects are restored before deletion. Handles stay on the GUI thread.
use alloc::{string::String, vec::Vec};
use asm_calculator::{
    model::id::*,
    view::{Font, Icon, Ink as C, Kind as K, Node, Rect as R, Scene, HEIGHT, WIDTH},
};
use core::ptr::null_mut;
use windows_sys::{
    core::w,
    Win32::{Foundation::*, Graphics::Gdi::*},
};

pub fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn color(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}
pub fn px(value: i32, dpi: i32) -> i32 {
    (value * dpi + 48) / 96
}
pub fn rect(r: R, dpi: i32) -> RECT {
    RECT {
        left: px(r.0, dpi),
        top: px(r.1, dpi),
        right: px(r.0 + r.2, dpi),
        bottom: px(r.1 + r.3, dpi),
    }
}

struct Bitmap {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
}
impl Bitmap {
    unsafe fn new(reference: HDC, w: i32, h: i32) -> Self {
        let dc = CreateCompatibleDC(reference);
        let bitmap = CreateCompatibleBitmap(reference, w, h);
        let old = SelectObject(dc, bitmap);
        Self { dc, bitmap, old }
    }
}
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
const FONT_SPECS: [(i32, i32, bool); 12] = [
    (12, 400, false),
    (13, 400, false),
    (13, 600, false),
    (12, 600, false),
    (12, 400, true),
    (13, 400, true),
    (15, 400, true),
    (13, 600, true),
    (14, 400, true),
    (25, 600, true),
    (12, 600, true),
    (14, 600, true),
];
pub struct Paint {
    surface: Bitmap,
    icon: Bitmap,
    fonts: [HFONT; 12],
    metrics: [i32; 12],
    brushes: [HBRUSH; 2],
    pub dpi: i32,
    pub light: bool,
}
impl Drop for Paint {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.surface.dc, GetStockObject(DEFAULT_GUI_FONT));
            for f in self.fonts {
                DeleteObject(f);
            }
            for b in self.brushes {
                DeleteObject(b);
            }
        }
    }
}
impl Paint {
    pub unsafe fn new(win: HWND, dpi: i32) -> Self {
        let dc = GetDC(win);
        let surface = Bitmap::new(dc, px(WIDTH, dpi), px(HEIGHT, dpi));
        let icon = Bitmap::new(dc, 96, 96);
        ReleaseDC(win, dc);
        let fonts = FONT_SPECS.map(|(size, weight, mono)| {
            let family = if mono {
                w!("Cascadia Mono")
            } else {
                w!("Segoe UI")
            };
            let f = CreateFontW(
                -px(size, dpi),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                if mono { FIXED_PITCH as u32 } else { 0 },
                family,
            );
            if mono {
                let old = SelectObject(surface.dc, f);
                let mut face = [0u16; 64];
                GetTextFaceW(surface.dc, 64, face.as_mut_ptr());
                SelectObject(surface.dc, old);
                if !String::from_utf16_lossy(&face).starts_with("Cascadia") {
                    DeleteObject(f);
                    return CreateFontW(
                        -px(size, dpi),
                        0,
                        0,
                        0,
                        weight,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET as u32,
                        0,
                        0,
                        CLEARTYPE_QUALITY as u32,
                        FIXED_PITCH as u32,
                        w!("Consolas"),
                    );
                }
            }
            f
        });
        let metrics = fonts.map(|font| {
            let old = SelectObject(surface.dc, font);
            let mut m = TEXTMETRICW::default();
            GetTextMetricsW(surface.dc, &mut m);
            SelectObject(surface.dc, old);
            m.tmHeight
        });
        SetBkMode(surface.dc, TRANSPARENT as i32);
        SetStretchBltMode(surface.dc, HALFTONE);
        let brushes = [false, true].map(|l| CreateSolidBrush(color(C::Inset.rgb(l))));
        Self {
            surface,
            icon,
            dpi,
            fonts,
            metrics,
            brushes,
            light: false,
        }
    }
    pub fn font(&self, f: Font) -> HFONT {
        self.fonts[f as usize]
    }
    pub fn rgb(&self, c: C) -> u32 {
        color(c.rgb(self.light))
    }
    pub fn brush(&self) -> HBRUSH {
        self.brushes[self.light as usize]
    }
    pub fn pos(&self, n: &Node) -> RECT {
        let mut r = rect(n.rect, self.dpi);
        if n.kind == K::Edit {
            let pad = px(if n.id == COUNT { 5 } else { 9 }, self.dpi);
            let h = self.metrics[n.font as usize];
            r.left += pad;
            r.right -= pad;
            r.top = (r.top + r.bottom - h) / 2;
            r.bottom = r.top + h;
        }
        r
    }
    pub unsafe fn blit(&self, dc: HDC, r: RECT) {
        BitBlt(
            dc,
            0,
            0,
            r.right - r.left,
            r.bottom - r.top,
            self.surface.dc,
            r.left,
            r.top,
            SRCCOPY,
        );
    }
    pub unsafe fn restore(&self, dc: HDC, r: RECT) {
        BitBlt(
            dc,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            self.surface.dc,
            r.left,
            r.top,
            SRCCOPY,
        );
    }
    unsafe fn shape(&self, r: R, fill: C, edge: C, rad: i32) {
        let dc = self.surface.dc;
        let p = rect(r, self.dpi);
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SetDCBrushColor(dc, self.rgb(fill));
        if rad == 0 && fill == edge {
            FillRect(dc, &p, GetStockObject(DC_BRUSH));
            return;
        }
        SelectObject(dc, GetStockObject(DC_PEN));
        SetDCPenColor(dc, self.rgb(edge));
        let d = px(rad * 2, self.dpi);
        RoundRect(dc, p.left, p.top, p.right, p.bottom, d, d);
    }
    unsafe fn measure(&self, s: &str, f: Font) -> i32 {
        let dc = self.surface.dc;
        SelectObject(dc, self.font(f));
        let text = utf16(s);
        let mut size = SIZE::default();
        GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut size);
        size.cx
    }
    pub unsafe fn text(&self, dc: HDC, mut r: RECT, s: &str, f: Font, ink: C, center: bool) {
        if s.is_empty() {
            return;
        }
        let raw = utf16(s);
        let old = SelectObject(dc, self.font(f));
        SetTextColor(dc, self.rgb(ink));
        SetBkMode(dc, TRANSPARENT as i32);
        let flags = DT_SINGLELINE
            | DT_VCENTER
            | DT_NOPREFIX
            | DT_END_ELLIPSIS
            | if center { DT_CENTER } else { DT_LEFT };
        DrawTextW(dc, raw.as_ptr(), raw.len() as i32 - 1, &mut r, flags);
        SelectObject(dc, old);
    }
    // Draw the small toolbar icons on a supersampled scratch surface.
    unsafe fn glyph(&self, icon: Icon, x: i32, y: i32, d: i32, fg: C, bg: C) {
        let dc = self.icon.dc;
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SetDCBrushColor(dc, self.rgb(bg));
        FillRect(
            dc,
            &RECT {
                left: 0,
                top: 0,
                right: 96,
                bottom: 96,
            },
            GetStockObject(DC_BRUSH),
        );
        let p = CreatePen(PS_SOLID, 7, self.rgb(fg));
        let old = SelectObject(dc, p);
        SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
        let line = |points: &[(i32, i32)]| {
            MoveToEx(dc, points[0].0 * 4, points[0].1 * 4, null_mut());
            for &(a, b) in &points[1..] {
                LineTo(dc, a * 4, b * 4);
            }
        };
        match icon {
            Icon::Calc => {
                RoundRect(dc, 16, 8, 80, 88, 16, 16);
                line(&[(8, 7), (16, 7)]);
                for a in [8, 12, 16] {
                    for b in [12, 17] {
                        line(&[(a, b), (a + 1, b)])
                    }
                }
            }
            Icon::Convert => {
                line(&[(3, 7), (21, 7), (17, 3)]);
                line(&[(21, 17), (3, 17), (7, 21)]);
            }
            Icon::Swap => {
                line(&[(7, 21), (7, 3), (3, 7)]);
                line(&[(17, 3), (17, 21), (21, 17)]);
            }
            Icon::Copy => {
                RoundRect(dc, 28, 32, 84, 88, 16, 16);
                line(&[(4, 17), (3, 16), (3, 4), (5, 2), (14, 2), (16, 4)]);
            }
            Icon::Clear => {
                line(&[(22, 21), (8, 21), (2, 15), (14, 2), (22, 10), (11, 21)]);
                line(&[(7, 10), (15, 17)]);
            }
            Icon::Arrow => {
                line(&[(3, 12), (21, 12)]);
                line(&[(14, 5), (21, 12), (14, 19)]);
            }
            Icon::Pin => {
                line(&[(8, 3), (16, 3)]);
                line(&[(9, 3), (9, 9), (5, 15), (19, 15), (15, 9), (15, 3)]);
                line(&[(12, 15), (12, 22)]);
            }
            Icon::Sun => {
                Ellipse(dc, 30, 30, 66, 66);
                for (a, b) in [
                    (1, 0),
                    (0, 1),
                    (-1, 0),
                    (0, -1),
                    (1, 1),
                    (-1, 1),
                    (1, -1),
                    (-1, -1),
                ] {
                    let step = if a * b == 0 { 9 } else { 6 };
                    line(&[
                        (12 + a * step, 12 + b * step),
                        (12 + a * (step + 2), 12 + b * (step + 2)),
                    ])
                }
            }
            Icon::Moon => line(&[
                (10, 3),
                (5, 6),
                (3, 11),
                (4, 16),
                (8, 20),
                (13, 21),
                (18, 19),
                (21, 15),
                (16, 15),
                (12, 13),
                (9, 9),
                (10, 3),
            ]),
            Icon::Help => {
                Ellipse(dc, 8, 8, 88, 88);
                line(&[
                    (9, 9),
                    (10, 7),
                    (13, 7),
                    (15, 8),
                    (15, 10),
                    (12, 13),
                    (12, 14),
                ]);
                line(&[(12, 17), (12, 18)]);
            }
            Icon::Blank => {}
        }
        SelectObject(dc, old);
        DeleteObject(p);
        SetBrushOrgEx(self.surface.dc, 0, 0, null_mut());
        StretchBlt(self.surface.dc, x, y, d, d, dc, 0, 0, 96, 96, SRCCOPY);
    }
    pub unsafe fn draw(&self, scene: &Scene, focus: u16, hover: u16, down: u16) {
        self.shape(R(0, 0, WIDTH, HEIGHT), C::Canvas, C::Canvas, 0);
        let dc = self.surface.dc;
        let calculator = scene.get(A).is_some();
        for n in &scene.nodes {
            let R(x, y, w, h) = n.rect;
            let kind = n.kind;
            let hot = hover != 0 && hover == n.id && n.enabled;
            let focused = focus != 0 && focus == n.id;
            let pressed = down != 0 && down == n.id;
            let mut fg = n.ink;
            let mut bg = if y < 42 {
                C::Bar
            } else if (x >= 469 && calculator) || (y >= 333 && !calculator) {
                C::Palette
            } else if (158..333).contains(&y) && calculator {
                C::Readout
            } else {
                C::Canvas
            };
            let mut area = rect(n.rect, self.dpi);
            let mut center = n.center;
            let mut fill = n.fill;
            match kind {
                K::Key => {
                    fill = Some(if n.active {
                        fg = C::On;
                        C::Highlight
                    } else if hot {
                        C::Hover
                    } else {
                        C::Key
                    });
                }
                K::Tool | K::Segment => {
                    if n.active {
                        fill = Some(C::Tint);
                        fg = C::Accent
                    } else if hot {
                        fill = Some(C::Hover);
                        fg = C::Text
                    } else if kind == K::Segment {
                        bg = C::Inset
                    }
                }
                K::Tab => {
                    if hot {
                        self.shape(R(x + 3, y + 5, w - 6, h - 10), C::Hover, C::Hover, 3);
                        bg = C::Hover;
                        fg = C::Text
                    }
                    if n.active {
                        fg = C::Accent;
                        self.shape(R(x + 5, y + h - 2, w - 10, 2), C::Accent, C::Accent, 0)
                    }
                }
                K::Edit => {
                    let edge = if n.invalid {
                        C::Error
                    } else if focused {
                        C::Accent
                    } else if hot {
                        C::Muted
                    } else {
                        C::Edge
                    };
                    self.shape(n.rect, C::Inset, if n.enabled { edge } else { C::Rule }, 3);
                    if focused {
                        self.shape(R(x + 2, y + h - 2, w - 4, 2), edge, edge, 0)
                    }
                    area = self.pos(n);
                    if n.invalid {
                        fg = C::Error
                    }
                    if n.id == FIELD + 3 && !n.invalid && !focused {
                        let raw = scene.binary.as_deref().unwrap_or_default();
                        if !raw.is_empty() {
                            let parts = raw.len() as i32 / 8;
                            let step = px(69, self.dpi).min((area.right - area.left) / parts);
                            for (i, part) in raw.as_bytes().as_chunks::<8>().0.iter().enumerate() {
                                let left = area.left + step * i as i32;
                                self.text(
                                    dc,
                                    RECT {
                                        left,
                                        right: left + step,
                                        ..area
                                    },
                                    core::str::from_utf8(part).unwrap(),
                                    Font::Mono,
                                    if i % 2 == 0 { fg } else { C::Secondary },
                                    false,
                                );
                            }
                            continue;
                        }
                    }
                    fill = None;
                }
                K::Check => {
                    let tx = x;
                    let ty = y + (h - 14) / 2;
                    let shade = if n.active { C::Highlight } else { C::Inset };
                    self.shape(
                        R(tx, ty, 14, 14),
                        shade,
                        if hot || n.active {
                            C::Highlight
                        } else {
                            C::Muted
                        },
                        2,
                    );
                    if n.active {
                        self.text(
                            dc,
                            rect(R(tx, ty - 1, 14, 16), self.dpi),
                            "✓",
                            Font::Strong,
                            C::On,
                            true,
                        );
                    }
                    area.left += px(19, self.dpi);
                }
                K::Combo => {
                    fill = Some(if hot { C::Hover } else { C::Key });
                    area.left += px(8, self.dpi);
                }
                K::Value if hot => fg = C::Accent,
                _ => {}
            }
            if pressed && kind != K::Check {
                fill = Some(C::Hover);
                fg = C::Text
            }
            if !n.enabled {
                fg = C::Muted
            }
            if let Some(c) = fill {
                self.shape(
                    n.rect,
                    c,
                    n.border.unwrap_or(c),
                    if n.border.is_some() {
                        4
                    } else if kind == K::Block {
                        0
                    } else {
                        3
                    },
                );
                bg = c;
            }
            if kind == K::Combo {
                self.text(
                    dc,
                    rect(R(x + w - 22, y, 19, h), self.dpi),
                    "⌄",
                    Font::Title,
                    C::Secondary,
                    true,
                );
            }
            if n.icon != Icon::Blank {
                let size = px(
                    if kind == K::Tab || y < 42 {
                        18
                    } else if n.icon == Icon::Arrow {
                        14
                    } else {
                        16
                    },
                    self.dpi,
                );
                let gap = if n.text.is_empty() {
                    0
                } else {
                    px(5, self.dpi)
                };
                let start = area.left
                    + (area.right - area.left - size - gap - self.measure(&n.text, n.font)) / 2;
                self.glyph(
                    n.icon,
                    start,
                    area.top + (area.bottom - area.top - size) / 2,
                    size,
                    fg,
                    bg,
                );
                area.left = start + size + gap;
                center = false;
            }
            if n.text.contains('\n') {
                let height = px(17, self.dpi);
                let mid = (area.top + area.bottom) / 2;
                for (i, line) in n.text.split('\n').enumerate() {
                    let top = mid - height + height * i as i32;
                    self.text(
                        dc,
                        RECT {
                            top,
                            bottom: top + height,
                            ..area
                        },
                        line,
                        n.font,
                        fg,
                        false,
                    )
                }
            } else {
                self.text(dc, area, &n.text, n.font, fg, center);
            }
            if focused && kind != K::Edit {
                let mut p = rect(n.rect, self.dpi);
                InflateRect(&mut p, -1, -1);
                SelectObject(dc, GetStockObject(DC_PEN));
                SetDCPenColor(dc, self.rgb(C::Focus));
                SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
                RoundRect(
                    dc,
                    p.left,
                    p.top,
                    p.right,
                    p.bottom,
                    px(4, self.dpi),
                    px(4, self.dpi),
                );
            }
        }
    }
}
