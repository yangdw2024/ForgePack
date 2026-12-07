use crate::theme::{Rgb, ThemePalette};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush, DeleteDC,
    DeleteObject, DrawTextW, FillRect, GetDC, GetDeviceCaps, ReleaseDC, SelectObject, SetBkMode,
    SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    FF_DONTCARE, FW_BOLD, FW_NORMAL, HBITMAP, HBRUSH, HDC, HFONT, LOGFONTW, OUT_DEFAULT_PRECIS,
    SRCCOPY, TRANSPARENT,
};

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateFromHDC(hdc: HDC, graphics: *mut *mut c_void) -> i32;
    fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
    fn GdipSetSmoothingMode(graphics: *mut c_void, smoothing_mode: i32) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
    fn GdipCreateLineBrush(
        point1: *const GpPointF,
        point2: *const GpPointF,
        color1: u32,
        color2: u32,
        wrap_mode: i32,
        line_gradient: *mut *mut c_void,
    ) -> i32;
    fn GdipDeleteBrush(brush: *mut c_void) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
    fn GdipDeletePen(pen: *mut c_void) -> i32;
    fn GdipCreatePath(brush_mode: i32, path: *mut *mut c_void) -> i32;
    fn GdipDeletePath(path: *mut c_void) -> i32;
    fn GdipAddPathArc(
        path: *mut c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> i32;
    fn GdipClosePathFigure(path: *mut c_void) -> i32;
    fn GdipFillPath(graphics: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32;
    fn GdipDrawPath(graphics: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32;
    fn GdipFillEllipse(
        graphics: *mut c_void,
        brush: *mut c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> i32;
    fn GdipDrawEllipse(
        graphics: *mut c_void,
        pen: *mut c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> i32;
    fn GdipDrawLine(
        graphics: *mut c_void,
        pen: *mut c_void,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    ) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dw_attribute: u32,
        pv_attribute: *const c_void,
        cb_attribute: u32,
    ) -> i32;
}

#[link(name = "uxtheme")]
extern "system" {
    fn SetWindowTheme(hwnd: HWND, psz_sub_app_name: *const u16, psz_sub_id_list: *const u16)
        -> i32;
}

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: usize,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpPointF {
    x: f32,
    y: f32,
}

pub struct GdiPlusGuard {
    token: usize,
}

impl GdiPlusGuard {
    pub fn init() -> Self {
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let mut token = 0usize;
        unsafe {
            let _ = GdiplusStartup(&mut token, &input, null_mut());
        }
        Self { token }
    }
}

impl Drop for GdiPlusGuard {
    fn drop(&mut self) {
        if self.token != 0 {
            unsafe {
                GdiplusShutdown(self.token);
            }
        }
    }
}

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub const fn int_resource(id: u16) -> *const u16 {
    std::ptr::without_provenance(id as usize)
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Apply Windows 11 DWM immersive dark/light mode, rounded corners, and header-matched caption bar.
///
/// # Safety
/// `hwnd` must be a valid top-level Win32 window handle or null.
pub unsafe fn apply_dwm_chrome(hwnd: HWND, pal: &ThemePalette) {
    let dark: i32 = if pal.is_dark { 1 } else { 0 };
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    const DWMWA_TEXT_COLOR: u32 = 36;
    const DWMWCP_ROUND: i32 = 2;

    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        (&dark as *const i32).cast(),
        std::mem::size_of::<i32>() as u32,
    );
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        (&DWMWCP_ROUND as *const i32).cast(),
        std::mem::size_of::<i32>() as u32,
    );
    let caption_cr = pal.header_bg.colorref();
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_CAPTION_COLOR,
        (&caption_cr as *const u32).cast(),
        std::mem::size_of::<u32>() as u32,
    );
    let text_cr = pal.text_primary.colorref();
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_TEXT_COLOR,
        (&text_cr as *const u32).cast(),
        std::mem::size_of::<u32>() as u32,
    );
    let border_cr = pal.border.colorref();
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        (&border_cr as *const u32).cast(),
        std::mem::size_of::<u32>() as u32,
    );
}

/// Apply native Explorer / DarkMode_Explorer scrollbar & theme styling to child controls.
///
/// # Safety
/// `hwnd` must be a valid Win32 control handle or null.
pub unsafe fn apply_control_theme(hwnd: HWND, is_dark: bool) {
    if hwnd.is_null() {
        return;
    }
    let name = to_wide(if is_dark {
        "DarkMode_Explorer"
    } else {
        "Explorer"
    });
    let _ = SetWindowTheme(hwnd, name.as_ptr(), null());
}

unsafe extern "system" fn enum_font_cb(
    _lf: *const LOGFONTW,
    _tm: *const c_void,
    _font_type: u32,
    lparam: isize,
) -> i32 {
    let found = &mut *(lparam as *mut bool);
    *found = true;
    0
}

#[link(name = "gdi32")]
extern "system" {
    fn EnumFontFamiliesExW(
        hdc: HDC,
        lp_logfont: *const LOGFONTW,
        lp_proc: Option<unsafe extern "system" fn(*const LOGFONTW, *const c_void, u32, isize) -> i32>,
        lparam: isize,
        dw_flags: u32,
    ) -> i32;
}

pub fn is_font_installed(face: &str) -> bool {
    unsafe {
        let hdc = GetDC(null_mut());
        if hdc.is_null() {
            return false;
        }
        let mut lf: LOGFONTW = std::mem::zeroed();
        lf.lfCharSet = DEFAULT_CHARSET;
        let wide = to_wide(face);
        let copy_len = wide.len().min(lf.lfFaceName.len());
        lf.lfFaceName[..copy_len].copy_from_slice(&wide[..copy_len]);
        let mut found = false;
        EnumFontFamiliesExW(hdc, &lf, Some(enum_font_cb), &mut found as *mut bool as isize, 0);
        ReleaseDC(null_mut(), hdc);
        found
    }
}

pub fn resolve_face(candidates: &[&str], fallback: &str) -> String {
    for &c in candidates {
        if is_font_installed(c) {
            return c.to_string();
        }
    }
    fallback.to_string()
}

pub fn create_cleartype_font(candidates: &[&str], pt: i32, bold: bool) -> HFONT {
    let face = resolve_face(candidates, "Microsoft YaHei UI");
    unsafe {
        let hdc = GetDC(null_mut());
        const LOGPIXELSY: i32 = 90;
        let dpi = if hdc.is_null() {
            96
        } else {
            GetDeviceCaps(hdc, LOGPIXELSY)
        };
        if !hdc.is_null() {
            ReleaseDC(null_mut(), hdc);
        }
        let height = -((pt * dpi + 36) / 72);
        let wface = to_wide(&face);
        CreateFontW(
            height,
            0,
            0,
            0,
            if bold { FW_BOLD as i32 } else { FW_NORMAL as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            wface.as_ptr(),
        )
    }
}

unsafe fn build_round_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> *mut c_void {
    let mut path: *mut c_void = null_mut();
    if GdipCreatePath(0, &mut path) != 0 || path.is_null() {
        return null_mut();
    }
    let max_r = (w.min(h) * 0.5).max(0.5);
    let r = radius.min(max_r).max(0.5);
    let d = r * 2.0;
    let _ = GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    let _ = GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    let _ = GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    let _ = GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    let _ = GdipClosePathFigure(path);
    path
}

/// Fill an anti-aliased rounded rectangle with optional border stroke via GDI+.
///
/// # Safety
/// `hdc` must be a valid Win32 device context handle.
#[allow(clippy::too_many_arguments)]
pub unsafe fn fill_round_rect_aa(
    hdc: HDC,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: f32,
    fill: Rgb,
    alpha: u8,
    stroke: Option<(Rgb, f32)>,
) {
    if w <= 1 || h <= 1 {
        return;
    }
    let mut g: *mut c_void = null_mut();
    if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
        return;
    }
    let _ = GdipSetSmoothingMode(g, 4); // AntiAlias
    let path = build_round_rect_path(x as f32, y as f32, (w - 1) as f32, (h - 1) as f32, radius);
    if !path.is_null() {
        let mut brush: *mut c_void = null_mut();
        if GdipCreateSolidFill(fill.argb(alpha), &mut brush) == 0 && !brush.is_null() {
            let _ = GdipFillPath(g, brush, path);
            let _ = GdipDeleteBrush(brush);
        }
        if let Some((sc, sw)) = stroke {
            let mut pen: *mut c_void = null_mut();
            if GdipCreatePen1(sc.argb(255), sw, 2, &mut pen) == 0 && !pen.is_null() {
                let _ = GdipDrawPath(g, pen, path);
                let _ = GdipDeletePen(pen);
            }
        }
        let _ = GdipDeletePath(path);
    }
    let _ = GdipDeleteGraphics(g);
}

/// Fill an anti-aliased rounded rectangle with a two-stop linear gradient.
///
/// # Safety
/// `hdc` must be a valid Win32 device context handle.
#[allow(clippy::too_many_arguments)]
pub unsafe fn fill_round_gradient_aa(
    hdc: HDC,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: f32,
    c1: Rgb,
    c2: Rgb,
    stroke: Option<(Rgb, f32)>,
) {
    if w <= 1 || h <= 1 {
        return;
    }
    let mut g: *mut c_void = null_mut();
    if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
        return;
    }
    let _ = GdipSetSmoothingMode(g, 4);
    let path = build_round_rect_path(x as f32, y as f32, (w - 1) as f32, (h - 1) as f32, radius);
    if !path.is_null() {
        let p1 = GpPointF {
            x: x as f32,
            y: y as f32,
        };
        let p2 = GpPointF {
            x: (x + w) as f32,
            y: (y + h) as f32,
        };
        let mut brush: *mut c_void = null_mut();
        if GdipCreateLineBrush(&p1, &p2, c1.argb(255), c2.argb(255), 1, &mut brush) == 0
            && !brush.is_null()
        {
            let _ = GdipFillPath(g, brush, path);
            let _ = GdipDeleteBrush(brush);
        }
        if let Some((sc, sw)) = stroke {
            let mut pen: *mut c_void = null_mut();
            if GdipCreatePen1(sc.argb(255), sw, 2, &mut pen) == 0 && !pen.is_null() {
                let _ = GdipDrawPath(g, pen, path);
                let _ = GdipDeletePen(pen);
            }
        }
        let _ = GdipDeletePath(path);
    }
    let _ = GdipDeleteGraphics(g);
}

/// Draw an anti-aliased filled circle with optional stroke.
///
/// # Safety
/// `hdc` must be a valid Win32 device context handle.
pub unsafe fn fill_circle_aa(
    hdc: HDC,
    cx: f32,
    cy: f32,
    r: f32,
    fill: Rgb,
    stroke: Option<(Rgb, f32)>,
) {
    let mut g: *mut c_void = null_mut();
    if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
        return;
    }
    let _ = GdipSetSmoothingMode(g, 4);
    let x = cx - r;
    let y = cy - r;
    let d = r * 2.0;
    let mut brush: *mut c_void = null_mut();
    if GdipCreateSolidFill(fill.argb(255), &mut brush) == 0 && !brush.is_null() {
        let _ = GdipFillEllipse(g, brush, x, y, d, d);
        let _ = GdipDeleteBrush(brush);
    }
    if let Some((sc, sw)) = stroke {
        let mut pen: *mut c_void = null_mut();
        if GdipCreatePen1(sc.argb(255), sw, 2, &mut pen) == 0 && !pen.is_null() {
            let _ = GdipDrawEllipse(g, pen, x, y, d, d);
            let _ = GdipDeletePen(pen);
        }
    }
    let _ = GdipDeleteGraphics(g);
}

/// Draw an anti-aliased line segment via GDI+.
///
/// # Safety
/// `hdc` must be a valid Win32 device context handle.
pub unsafe fn draw_line_aa(hdc: HDC, x1: f32, y1: f32, x2: f32, y2: f32, color: Rgb, width: f32) {
    let mut g: *mut c_void = null_mut();
    if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
        return;
    }
    let _ = GdipSetSmoothingMode(g, 4);
    let mut pen: *mut c_void = null_mut();
    if GdipCreatePen1(color.argb(255), width, 2, &mut pen) == 0 && !pen.is_null() {
        let _ = GdipDrawLine(g, pen, x1, y1, x2, y2);
        let _ = GdipDeletePen(pen);
    }
    let _ = GdipDeleteGraphics(g);
}

/// Dynamically hint Windows 10 1903+ / Windows 11 uxtheme dark context menus if supported.
pub fn apply_dark_menu_preference(is_dark: bool) {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const u8) -> *const c_void;
    }
    unsafe {
        let name = to_wide("uxtheme.dll");
        let mut hmod = GetModuleHandleW(name.as_ptr());
        if hmod.is_null() {
            hmod = LoadLibraryW(name.as_ptr());
        }
        if hmod.is_null() {
            return;
        }
        // Ordinal 135 = SetPreferredAppMode (1=AllowDark, 2=ForceDark, 3=ForceLight), 136 = FlushMenuThemes
        let fn135 = GetProcAddress(hmod, std::ptr::without_provenance(135));
        if !fn135.is_null() {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(fn135);
            let _ = set_mode(if is_dark { 2 } else { 3 });
        }
        let fn136 = GetProcAddress(hmod, std::ptr::without_provenance(136));
        if !fn136.is_null() {
            let flush: unsafe extern "system" fn() = std::mem::transmute(fn136);
            flush();
        }
    }
}

/// Draw crisp vector ForgePack cube emblem inside a rounded gradient badge.
///
/// # Safety
/// `hdc` must be a valid Win32 device context handle.
pub unsafe fn draw_forgepack_emblem(hdc: HDC, x: i32, y: i32, size: i32, pal: &ThemePalette) {
    fill_round_gradient_aa(
        hdc,
        x,
        y,
        size,
        size,
        9.0,
        pal.accent,
        pal.accent_hover,
        Some((Rgb(255, 255, 255), 0.7)),
    );
    let cx = x as f32 + size as f32 * 0.5;
    let cy = y as f32 + size as f32 * 0.52;
    let r = size as f32 * 0.28;
    let dx = r * 0.866;
    let dy = r * 0.5;
    let top = (cx, cy - r);
    let tr = (cx + dx, cy - dy);
    let br = (cx + dx, cy + dy);
    let bot = (cx, cy + r);
    let bl = (cx - dx, cy + dy);
    let tl = (cx - dx, cy - dy);

    let white = Rgb(255, 255, 255);
    let pts = [top, tr, br, bot, bl, tl, top];
    for w in pts.windows(2) {
        draw_line_aa(hdc, w[0].0, w[0].1, w[1].0, w[1].1, white, 1.6);
    }
    draw_line_aa(hdc, cx, cy, top.0, top.1, white, 1.4);
    draw_line_aa(hdc, cx, cy, br.0, br.1, white, 1.4);
    draw_line_aa(hdc, cx, cy, bl.0, bl.1, white, 1.4);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerButtonStyle {
    Primary,
    Secondary,
    SidebarTab { active: bool },
    Pill { active: bool },
    Dropdown,
}

/// Flicker-free double-buffered GDI+ owner-drawn Win32 button renderer.
///
/// # Safety
/// `hdc` and `font` must be valid Win32 GDI handles (`font` may be null).
#[allow(clippy::too_many_arguments)]
pub unsafe fn paint_owner_button(
    hdc: HDC,
    rect: RECT,
    text: &str,
    font: HFONT,
    style: OwnerButtonStyle,
    bg_parent: Rgb,
    pal: &ThemePalette,
    pressed: bool,
    disabled: bool,
    focused: bool,
) {
    let w = (rect.right - rect.left).max(1);
    let h = (rect.bottom - rect.top).max(1);

    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp: HBITMAP = CreateCompatibleBitmap(hdc, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);

    let local_rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    let parent_br: HBRUSH = CreateSolidBrush(bg_parent.colorref());
    FillRect(mem_dc, &local_rc, parent_br);
    DeleteObject(parent_br as _);

    let old_font = if !font.is_null() {
        SelectObject(mem_dc, font as _)
    } else {
        null_mut()
    };
    SetBkMode(mem_dc, TRANSPARENT as i32);

    match style {
        OwnerButtonStyle::Primary => {
            let (c1, c2, text_col) = if disabled {
                (
                    pal.control_bg,
                    pal.control_bg,
                    pal.text_muted,
                )
            } else if pressed {
                (
                    pal.accent.blend(Rgb(0, 0, 0), 18, 100),
                    pal.accent,
                    Rgb(255, 255, 255),
                )
            } else {
                (pal.accent, pal.accent_hover, Rgb(255, 255, 255))
            };
            let stroke = if focused && !disabled {
                Some((Rgb(255, 255, 255), 1.2))
            } else {
                Some((c2, 1.0))
            };
            fill_round_gradient_aa(mem_dc, 0, 0, w, h, 8.0, c1, c2, stroke);
            SetTextColor(mem_dc, text_col.colorref());
            let mut tr = local_rc;
            let wt = to_wide(text);
            const DT_CENTER: u32 = 0x01;
            const DT_VCENTER: u32 = 0x04;
            const DT_SINGLELINE: u32 = 0x20;
            DrawTextW(mem_dc, wt.as_ptr(), -1, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        OwnerButtonStyle::Secondary => {
            let fill = if disabled {
                pal.card_bg
            } else if pressed {
                pal.control_hover
            } else {
                pal.control_bg
            };
            let border = if disabled {
                pal.border
            } else if focused || pressed {
                pal.accent
            } else {
                pal.border_strong
            };
            fill_round_rect_aa(mem_dc, 0, 0, w, h, 7.0, fill, 255, Some((border, 1.0)));
            let text_col = if disabled {
                pal.text_muted
            } else {
                pal.text_primary
            };
            SetTextColor(mem_dc, text_col.colorref());
            let mut tr = local_rc;
            let wt = to_wide(text);
            DrawTextW(mem_dc, wt.as_ptr(), -1, &mut tr, 0x01 | 0x04 | 0x20);
        }
        OwnerButtonStyle::SidebarTab { active } => {
            if active {
                let soft_fill = bg_parent.blend(pal.accent, if pal.is_dark { 22 } else { 14 }, 100);
                fill_round_rect_aa(
                    mem_dc,
                    0,
                    0,
                    w,
                    h,
                    8.0,
                    soft_fill,
                    255,
                    Some((pal.accent.blend(bg_parent, 45, 100), 1.0)),
                );
                fill_round_rect_aa(mem_dc, 3, 7, 4, h - 14, 2.0, pal.accent, 255, None);
                SetTextColor(
                    mem_dc,
                    if pal.is_dark {
                        pal.text_primary.colorref()
                    } else {
                        pal.accent.colorref()
                    },
                );
            } else {
                if pressed {
                    fill_round_rect_aa(mem_dc, 0, 0, w, h, 8.0, pal.control_bg, 255, None);
                }
                SetTextColor(mem_dc, pal.text_secondary.colorref());
            }
            let mut tr = RECT {
                left: 16,
                top: 0,
                right: w - 8,
                bottom: h,
            };
            let wt = to_wide(text);
            DrawTextW(mem_dc, wt.as_ptr(), -1, &mut tr, 0x04 | 0x20);
        }
        OwnerButtonStyle::Pill { active } => {
            if active {
                fill_round_rect_aa(
                    mem_dc,
                    0,
                    0,
                    w,
                    h,
                    11.0,
                    pal.accent,
                    255,
                    None,
                );
                SetTextColor(mem_dc, Rgb(255, 255, 255).colorref());
            } else {
                let fill = if pressed { pal.control_hover } else { pal.control_bg };
                fill_round_rect_aa(mem_dc, 0, 0, w, h, 11.0, fill, 255, Some((pal.border, 1.0)));
                SetTextColor(mem_dc, pal.text_secondary.colorref());
            }
            let mut tr = local_rc;
            let wt = to_wide(text);
            DrawTextW(mem_dc, wt.as_ptr(), -1, &mut tr, 0x01 | 0x04 | 0x20);
        }
        OwnerButtonStyle::Dropdown => {
            let fill = if pressed { pal.control_bg } else { pal.input_bg };
            let border = if pressed || focused {
                pal.accent
            } else {
                pal.border_strong
            };
            fill_round_rect_aa(mem_dc, 0, 0, w, h, 7.0, fill, 255, Some((border, 1.0)));
            let ax = (w - 14) as f32;
            let ay = (h as f32) * 0.44;
            draw_line_aa(mem_dc, ax - 3.5, ay, ax, ay + 3.8, pal.text_muted, 1.4);
            draw_line_aa(mem_dc, ax, ay + 3.8, ax + 3.5, ay, pal.text_muted, 1.4);
            SetTextColor(mem_dc, pal.text_primary.colorref());
            let mut tr = RECT {
                left: 10,
                top: 0,
                right: w - 24,
                bottom: h,
            };
            let wt = to_wide(text);
            const DT_END_ELLIPSIS: u32 = 0x8000;
            DrawTextW(mem_dc, wt.as_ptr(), -1, &mut tr, 0x04 | 0x20 | DT_END_ELLIPSIS);
        }
    }

    if !old_font.is_null() {
        SelectObject(mem_dc, old_font);
    }

    BitBlt(hdc, rect.left, rect.top, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
}

/// Render parent window background into an offscreen bitmap and blit cleanly with zero flicker.
///
/// # Safety
/// `hwnd` and `hdc` must be valid Win32 window and device context handles.
pub unsafe fn paint_double_buffered<F>(hwnd: HWND, hdc: HDC, draw_fn: F)
where
    F: FnOnce(HDC, i32, i32),
{
    let mut rc: RECT = std::mem::zeroed();
    windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);

    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp as _);

    draw_fn(mem_dc, w, h);

    BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(mem_dc);
}
