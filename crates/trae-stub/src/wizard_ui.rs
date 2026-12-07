use crate::installer::{perform_installation, update_desktop_shortcuts_and_manifest, InstallOutcome};
use crate::win32_util::{
    get_window_text, msg_box, pick_folder, query_free_disk_mb, set_window_text, shell_execute_open,
};
use anyhow::Result;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::thread;
use trae_core::theme::{
    AppearanceConfig, Rgb, ThemePalette, UiAccentChoice, UiFontPreset, UiThemePreset,
};
use trae_core::win32_ui::{
    apply_control_theme, apply_dwm_chrome, create_cleartype_font, draw_forgepack_emblem,
    draw_line_aa, fill_circle_aa, fill_round_gradient_aa, fill_round_rect_aa, int_resource,
    paint_double_buffered, paint_owner_button, to_wide, GdiPlusGuard, OwnerButtonStyle,
};
use trae_core::{expand_constants, InstallerPayloadConfig, PackageFooter};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect,
    SelectObject, SetBkColor, SetBkMode, SetTextColor, HBRUSH, HDC, HFONT, PAINTSTRUCT,
    TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, DRAWITEMSTRUCT, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, ODS_DISABLED,
    ODS_FOCUS, ODS_SELECTED,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, IsDialogMessageW, LoadCursorW, LoadIconW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON,
    BS_OWNERDRAW, CS_HREDRAW, CS_VREDRAW, EN_CHANGE, ES_AUTOHSCROLL, ES_AUTOVSCROLL,
    ES_MULTILINE, ES_READONLY, GWLP_USERDATA, IDC_ARROW, IDYES, MB_ICONERROR, MB_ICONQUESTION,
    MB_OK, MB_YESNO, MSG, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_SHOW, WM_APP, WM_CLOSE,
    WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_DRAWITEM, WM_ERASEBKGND, WM_PAINT, WM_SETFONT, WNDCLASSEXW, WS_CAPTION, WS_CHILD,
    WS_GROUP, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const WIN_W: i32 = 680;
const WIN_H: i32 = 516;
const CLIENT_W: i32 = 664;
const CLIENT_H: i32 = 478;
const HEADER_H: i32 = 98;
const CARD_X: i32 = 22;
const CARD_Y: i32 = 112;
const CARD_W: i32 = 620;
const CARD_H: i32 = 294;
const FOOTER_Y: i32 = 418;

const ID_BTN_BACK: usize = 1001;
const ID_BTN_NEXT: usize = 1002;
const ID_BTN_CANCEL: usize = 1003;
const ID_BTN_CYCLE_THEME: usize = 1010;
const ID_BTN_CYCLE_FONT: usize = 1011;
const ID_RADIO_ACCEPT: usize = 1101;
const ID_RADIO_DECLINE: usize = 1102;
const ID_EDIT_DIR: usize = 1201;
const ID_BTN_BROWSE: usize = 1202;
const ID_CHK_DESKTOP: usize = 1401;
const ID_CHK_LAUNCH: usize = 1402;

const WM_APP_PROGRESS: u32 = WM_APP + 1;
const WM_APP_DONE: u32 = WM_APP + 2;
const WM_APP_ERROR: u32 = WM_APP + 3;

const BST_CHECKED: usize = 1;
const OPAQUE_MODE: i32 = 2;

const STEP_LABELS: [&str; 5] = ["欢迎", "协议", "目录", "安装", "完成"];

struct ProgressMsg {
    curr: usize,
    total: usize,
    rel_path: String,
}

struct InputFrame {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

struct WizardState {
    self_exe: PathBuf,
    footer: PackageFooter,
    config: InstallerPayloadConfig,
    current_page: usize,
    install_pct: usize,

    appearance: AppearanceConfig,
    palette: ThemePalette,
    font_normal: HFONT,
    font_title: HFONT,
    font_banner: HFONT,
    font_small: HFONT,
    font_mono: HFONT,

    brush_canvas: HBRUSH,
    brush_card: HBRUSH,
    brush_input: HBRUSH,

    themed_ui_ctrls: Vec<HWND>,
    themed_mono_ctrls: Vec<HWND>,
    page_frames: [Vec<InputFrame>; 5],
    page_controls: [Vec<HWND>; 5],

    btn_back: HWND,
    btn_next: HWND,
    btn_cancel: HWND,
    btn_theme_pill: HWND,
    btn_font_pill: HWND,

    radio_accept: HWND,
    radio_decline: HWND,

    edit_dir: HWND,
    lbl_space: HWND,

    lbl_status: HWND,
    edit_log: HWND,

    chk_desktop: HWND,
    chk_launch: HWND,

    outcome: Option<InstallOutcome>,
}

impl WizardState {
    fn rebuild_theme(&mut self, hwnd: HWND) {
        self.palette = self.appearance.resolved_palette();
        let pal = self.palette;
        unsafe {
            DeleteObject(self.brush_canvas as _);
            DeleteObject(self.brush_card as _);
            DeleteObject(self.brush_input as _);

            self.brush_canvas = CreateSolidBrush(pal.canvas_bg.colorref());
            self.brush_card = CreateSolidBrush(pal.card_bg.colorref());
            self.brush_input = CreateSolidBrush(pal.input_bg.colorref());

            DeleteObject(self.font_normal as _);
            DeleteObject(self.font_title as _);
            DeleteObject(self.font_banner as _);
            DeleteObject(self.font_small as _);
            DeleteObject(self.font_mono as _);

            let pt = self.appearance.scale.body_pt();
            let ui_faces = self.appearance.font.ui_face_candidates();
            let mono_faces = self.appearance.font.mono_face_candidates();

            self.font_normal = create_cleartype_font(ui_faces, pt, false);
            self.font_title = create_cleartype_font(ui_faces, pt + 3, true);
            self.font_banner = create_cleartype_font(ui_faces, pt + 4, true);
            self.font_small = create_cleartype_font(ui_faces, (pt - 1).max(8), false);
            self.font_mono = create_cleartype_font(mono_faces, (pt - 1).max(9), false);

            apply_dwm_chrome(hwnd, &pal);

            for &h in &self.themed_ui_ctrls {
                if !h.is_null() {
                    SendMessageW(h, WM_SETFONT, self.font_normal as usize, 0);
                    apply_control_theme(h, pal.is_dark);
                }
            }
            for &h in &self.themed_mono_ctrls {
                if !h.is_null() {
                    SendMessageW(h, WM_SETFONT, self.font_mono as usize, 0);
                    apply_control_theme(h, pal.is_dark);
                }
            }
            for &h in [self.page_controls[0].first(), self.page_controls[4].first()]
                .into_iter()
                .flatten()
            {
                SendMessageW(h, WM_SETFONT, self.font_title as usize, 0);
            }
            if !self.btn_theme_pill.is_null() {
                set_window_text(
                    self.btn_theme_pill,
                    &format!("皮肤: {}", self.appearance.theme.short_label_zh()),
                );
                SendMessageW(self.btn_theme_pill, WM_SETFONT, self.font_small as usize, 0);
            }
            if !self.btn_font_pill.is_null() {
                let short_f = self
                    .appearance
                    .font
                    .label_zh()
                    .split(' ')
                    .next()
                    .unwrap_or("字体");
                set_window_text(self.btn_font_pill, &format!("字体: {}", short_f));
                SendMessageW(self.btn_font_pill, WM_SETFONT, self.font_small as usize, 0);
            }
            InvalidateRect(hwnd, null(), 1);
        }
    }
}

pub fn run_wizard(
    self_exe: PathBuf,
    footer: PackageFooter,
    config: InstallerPayloadConfig,
) -> Result<()> {
    let _gdip = GdiPlusGuard::init();
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&icc);

        let hinstance = GetModuleHandleW(null());
        let class_name = to_wide("ForgePackWizardV3Class");

        let app_icon = LoadIconW(hinstance, int_resource(1));
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: app_icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: app_icon,
        };
        RegisterClassExW(&wc);

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let x = ((screen_w - WIN_W) / 2).max(0);
        let y = ((screen_h - WIN_H) / 2).max(0);

        let appearance = AppearanceConfig {
            theme: UiThemePreset::from_key(&config.setup.setup_theme)
                .unwrap_or(UiThemePreset::LinearCharcoal),
            accent: UiAccentChoice::from_key(&config.setup.setup_accent)
                .unwrap_or(UiAccentChoice::ThemeDefault),
            font: UiFontPreset::from_key(&config.setup.setup_font)
                .unwrap_or(UiFontPreset::ModernYaHei),
            scale: Default::default(),
        };
        let palette = appearance.resolved_palette();
        let pt = appearance.scale.body_pt();
        let ui_faces = appearance.font.ui_face_candidates();
        let mono_faces = appearance.font.mono_face_candidates();

        let state = Box::new(WizardState {
            self_exe,
            footer,
            config: config.clone(),
            current_page: 0,
            install_pct: 0,
            appearance,
            palette,
            font_normal: create_cleartype_font(ui_faces, pt, false),
            font_title: create_cleartype_font(ui_faces, pt + 3, true),
            font_banner: create_cleartype_font(ui_faces, pt + 4, true),
            font_small: create_cleartype_font(ui_faces, (pt - 1).max(8), false),
            font_mono: create_cleartype_font(mono_faces, (pt - 1).max(9), false),
            brush_canvas: CreateSolidBrush(palette.canvas_bg.colorref()),
            brush_card: CreateSolidBrush(palette.card_bg.colorref()),
            brush_input: CreateSolidBrush(palette.input_bg.colorref()),
            themed_ui_ctrls: Vec::new(),
            themed_mono_ctrls: Vec::new(),
            page_frames: Default::default(),
            page_controls: Default::default(),
            btn_back: null_mut(),
            btn_next: null_mut(),
            btn_cancel: null_mut(),
            btn_theme_pill: null_mut(),
            btn_font_pill: null_mut(),
            radio_accept: null_mut(),
            radio_decline: null_mut(),
            edit_dir: null_mut(),
            lbl_space: null_mut(),
            lbl_status: null_mut(),
            edit_log: null_mut(),
            chk_desktop: null_mut(),
            chk_launch: null_mut(),
            outcome: None,
        });

        let state_ptr = Box::into_raw(state);
        let title_str = format!("{} 安装程序", config.setup.app_name);
        let w_title = to_wide(&title_str);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            w_title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE,
            x,
            y,
            WIN_W,
            WIN_H,
            null_mut(),
            null_mut(),
            hinstance,
            state_ptr as *const _,
        );

        if hwnd.is_null() {
            let _ = Box::from_raw(state_ptr);
            anyhow::bail!("CreateWindowExW failed");
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    Ok(())
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
        let state_ptr = cs.lpCreateParams as *mut WizardState;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        let st = &mut *state_ptr;
        apply_dwm_chrome(hwnd, &st.palette);
        init_controls(hwnd, st);
        st.rebuild_theme(hwnd);
        show_page(hwnd, st, 0);
        return 0;
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WizardState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc: HDC = BeginPaint(hwnd, &mut ps);
            paint_double_buffered(hwnd, hdc, |mem_dc, w, h| {
                paint_wizard_chrome(mem_dc, w, h, state);
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, state.palette.text_primary.colorref());
            SetBkColor(hdc, state.palette.input_bg.colorref());
            state.brush_input as isize
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            let ctrl_hwnd = lparam as HWND;
            let is_title = state.page_controls[0].first() == Some(&ctrl_hwnd)
                || state.page_controls[4].first() == Some(&ctrl_hwnd);
            SetTextColor(
                hdc,
                if is_title {
                    state.palette.text_primary.colorref()
                } else {
                    state.palette.text_secondary.colorref()
                },
            );
            SetBkColor(hdc, state.palette.card_bg.colorref());
            SetBkMode(hdc, OPAQUE_MODE);
            state.brush_card as isize
        }
        WM_DRAWITEM => {
            let dis = &*(lparam as *const DRAWITEMSTRUCT);
            handle_draw_item(dis, state);
            1
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            handle_command(hwnd, state, id, code);
            0
        }
        WM_APP_PROGRESS => {
            let pmsg = Box::from_raw(lparam as *mut ProgressMsg);
            state.install_pct = (pmsg.curr * 100).checked_div(pmsg.total).unwrap_or(100).min(100);
            set_window_text(
                state.lbl_status,
                &format!("正在部署 ({}%): {}", state.install_pct, pmsg.rel_path),
            );
            append_log(state.edit_log, &format!("✓ {}\r\n", pmsg.rel_path));
            let pbar_rc = RECT {
                left: 44,
                top: 158,
                right: 620,
                bottom: 184,
            };
            InvalidateRect(hwnd, &pbar_rc, 0);
            0
        }
        WM_APP_DONE => {
            let outcome = Box::from_raw(lparam as *mut InstallOutcome);
            state.outcome = Some(*outcome);
            state.install_pct = 100;
            set_window_text(state.lbl_status, "部署完成！");
            show_page(hwnd, state, 4);
            0
        }
        WM_APP_ERROR => {
            let err_box = Box::from_raw(lparam as *mut String);
            msg_box(
                hwnd,
                "安装失败",
                &format!("安装过程中发生错误：\n{}", *err_box),
                MB_OK | MB_ICONERROR,
            );
            DestroyWindow(hwnd);
            0
        }
        WM_CLOSE => {
            if state.current_page == 3 {
                return 0;
            }
            if state.current_page == 4 {
                DestroyWindow(hwnd);
                return 0;
            }
            if msg_box(
                hwnd,
                "取消安装",
                "确定要退出安装程序吗？",
                MB_YESNO | MB_ICONQUESTION,
            ) == IDYES
            {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            DeleteObject(state.font_normal as _);
            DeleteObject(state.font_title as _);
            DeleteObject(state.font_banner as _);
            DeleteObject(state.font_small as _);
            DeleteObject(state.font_mono as _);
            DeleteObject(state.brush_canvas as _);
            DeleteObject(state.brush_card as _);
            DeleteObject(state.brush_input as _);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(state_ptr));
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn draw_rect_solid(hdc: HDC, l: i32, t: i32, r: i32, b: i32, rgb: Rgb) {
    let rc = RECT {
        left: l,
        top: t,
        right: r,
        bottom: b,
    };
    let br = CreateSolidBrush(rgb.colorref());
    FillRect(hdc, &rc, br);
    DeleteObject(br as _);
}

unsafe fn paint_wizard_chrome(hdc: HDC, w: i32, h: i32, state: &WizardState) {
    let pal = &state.palette;
    let cw = w.max(CLIENT_W);
    let ch = h.max(CLIENT_H);

    // 1. Canvas, Header & Footer surfaces
    draw_rect_solid(hdc, 0, 0, cw, ch, pal.canvas_bg);
    draw_rect_solid(hdc, 0, 0, cw, HEADER_H, pal.header_bg);
    draw_rect_solid(hdc, 0, FOOTER_Y, cw, ch, pal.sidebar_bg);
    draw_rect_solid(hdc, 0, HEADER_H, cw, HEADER_H + 1, pal.border);
    draw_rect_solid(hdc, 0, FOOTER_Y, cw, FOOTER_Y + 1, pal.border);

    // 2. Top Brand Emblem + App Title
    draw_forgepack_emblem(hdc, 22, 16, 36, pal);
    SetBkMode(hdc, TRANSPARENT as i32);
    let old_font = SelectObject(hdc, state.font_banner as _);
    SetTextColor(hdc, pal.text_primary.colorref());
    let title_line = format!(
        "{} {}",
        state.config.setup.app_name, state.config.setup.app_version
    );
    let wt = to_wide(&title_line);
    let mut t_rc = RECT {
        left: 68,
        top: 15,
        right: 430,
        bottom: 39,
    };
    DrawTextW(hdc, wt.as_ptr(), -1, &mut t_rc, 0);

    SelectObject(hdc, state.font_small as _);
    SetTextColor(hdc, pal.text_muted.colorref());
    let pub_sub = format!("{} · ForgePack v3.1 安装向导", state.config.setup.app_publisher);
    let wsub = to_wide(&pub_sub);
    let mut s_rc = RECT {
        left: 68,
        top: 39,
        right: 430,
        bottom: 58,
    };
    DrawTextW(hdc, wsub.as_ptr(), -1, &mut s_rc, 0);

    // 3. Connected 5-step indicator in Header (y=68..92)
    let start_x = 46.0_f32;
    let step_dx = 142.0_f32;
    let step_y = 75.0_f32;
    for i in 0..4 {
        let x1 = start_x + (i as f32) * step_dx + 48.0;
        let x2 = start_x + ((i + 1) as f32) * step_dx - 12.0;
        let line_col = if i < state.current_page {
            pal.accent
        } else {
            pal.border_strong
        };
        draw_line_aa(hdc, x1, step_y, x2, step_y, line_col, 2.0);
    }

    for (i, lbl) in STEP_LABELS.iter().enumerate() {
        let cx = start_x + (i as f32) * step_dx;
        let (dot_fill, dot_border, lbl_col) = if i < state.current_page {
            (pal.ok, pal.ok, pal.text_secondary)
        } else if i == state.current_page {
            (pal.accent, pal.accent_hover, pal.text_primary)
        } else {
            (pal.control_bg, pal.border_strong, pal.text_muted)
        };
        fill_circle_aa(hdc, cx, step_y, 7.5, dot_fill, Some((dot_border, 1.0)));

        SetTextColor(hdc, lbl_col.colorref());
        let wl = to_wide(lbl);
        let mut l_rc = RECT {
            left: (cx + 12.0) as i32,
            top: (step_y - 8.5) as i32,
            right: (cx + 58.0) as i32,
            bottom: (step_y + 10.0) as i32,
        };
        DrawTextW(hdc, wl.as_ptr(), -1, &mut l_rc, 0);
    }

    // 4. Elevated Central Card
    fill_round_rect_aa(
        hdc,
        CARD_X,
        CARD_Y,
        CARD_W,
        CARD_H,
        12.0,
        pal.card_bg,
        255,
        Some((pal.border, 1.0)),
    );

    // 5. Rounded input frames for the active page
    for fr in &state.page_frames[state.current_page.min(4)] {
        fill_round_rect_aa(
            hdc,
            fr.x,
            fr.y,
            fr.w,
            fr.h,
            7.0,
            pal.input_bg,
            255,
            Some((pal.border_strong, 1.0)),
        );
    }

    // 6. Custom page graphics (Welcome hero badge / Progress pill / Finish checkmark)
    match state.current_page {
        0 => {
            fill_round_rect_aa(
                hdc,
                46,
                298,
                572,
                78,
                8.0,
                pal.canvas_bg,
                255,
                Some((pal.border, 1.0)),
            );
            SetTextColor(hdc, pal.text_muted.colorref());
            let vol_label = if state.config.volumes.is_empty() {
                "单文件固体压缩封装"
            } else {
                "多卷高速流式分片封装"
            };
            let meta = format!(
                "封装方式: {}   ·   算法: {:?}   ·   原生自卸载: unins000.exe",
                vol_label, state.config.compression_method
            );
            let wm = to_wide(&meta);
            let mut m_rc = RECT {
                left: 62,
                top: 326,
                right: 602,
                bottom: 356,
            };
            DrawTextW(hdc, wm.as_ptr(), -1, &mut m_rc, 0);
        }
        3 => {
            // Antialiased GDI+ Progress Track & Gradient Pill
            let px = 44;
            let py = 160;
            let pw = 576;
            let ph = 14;
            fill_round_rect_aa(
                hdc,
                px,
                py,
                pw,
                ph,
                7.0,
                pal.input_bg,
                255,
                Some((pal.border, 1.0)),
            );
            let fill_w = ((pw as usize * state.install_pct) / 100) as i32;
            if fill_w >= 8 {
                fill_round_gradient_aa(
                    hdc,
                    px + 1,
                    py + 1,
                    (fill_w - 2).max(6),
                    ph - 2,
                    6.0,
                    pal.accent,
                    pal.accent_hover,
                    None,
                );
            }
        }
        4 => {
            fill_circle_aa(hdc, 62.0, 152.0, 18.0, pal.ok, None);
            let white = Rgb(255, 255, 255);
            draw_line_aa(hdc, 54.0, 152.0, 60.0, 158.0, white, 2.4);
            draw_line_aa(hdc, 60.0, 158.0, 71.0, 146.0, white, 2.4);
        }
        _ => {}
    }

    SelectObject(hdc, old_font);
}

unsafe fn handle_draw_item(dis: &DRAWITEMSTRUCT, state: &WizardState) {
    let id = dis.CtlID as usize;
    let pressed = (dis.itemState & ODS_SELECTED) != 0;
    let disabled = (dis.itemState & ODS_DISABLED) != 0;
    let focused = (dis.itemState & ODS_FOCUS) != 0;
    let pal = &state.palette;
    let text = get_window_text(dis.hwndItem);

    let (style, bg_parent, font) = match id {
        ID_BTN_NEXT => (OwnerButtonStyle::Primary, pal.sidebar_bg, state.font_normal),
        ID_BTN_BACK | ID_BTN_CANCEL => (OwnerButtonStyle::Secondary, pal.sidebar_bg, state.font_normal),
        ID_BTN_CYCLE_THEME | ID_BTN_CYCLE_FONT => {
            (OwnerButtonStyle::Pill { active: false }, pal.header_bg, state.font_small)
        }
        _ => (OwnerButtonStyle::Secondary, pal.card_bg, state.font_normal),
    };

    paint_owner_button(
        dis.hDC,
        dis.rcItem,
        &text,
        font,
        style,
        bg_parent,
        pal,
        pressed,
        disabled,
        focused,
    );
}

#[allow(clippy::too_many_arguments)]
unsafe fn create_ctrl(
    state: &mut WizardState,
    parent: HWND,
    class: &str,
    text: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: usize,
    is_mono: bool,
) -> HWND {
    let w_cls = to_wide(class);
    let w_txt = to_wide(text);
    let ctrl = CreateWindowExW(
        0,
        w_cls.as_ptr(),
        w_txt.as_ptr(),
        style,
        x,
        y,
        w,
        h,
        parent,
        id as _,
        GetModuleHandleW(null()),
        null(),
    );
    if !ctrl.is_null() {
        let f = if is_mono { state.font_mono } else { state.font_normal };
        SendMessageW(ctrl, WM_SETFONT, f as usize, 1);
        apply_control_theme(ctrl, state.palette.is_dark);
        if is_mono {
            state.themed_mono_ctrls.push(ctrl);
        } else {
            state.themed_ui_ctrls.push(ctrl);
        }
    }
    ctrl
}

unsafe fn init_controls(hwnd: HWND, state: &mut WizardState) {
    let app_name = state.config.setup.app_name.clone();
    let app_ver = state.config.setup.app_version.clone();
    let publisher = state.config.setup.app_publisher.clone();

    // Header Live Theme & Font Pills
    state.btn_theme_pill = create_ctrl(
        state,
        hwnd,
        "BUTTON",
        "皮肤",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        444,
        18,
        104,
        26,
        ID_BTN_CYCLE_THEME,
        false,
    );
    state.btn_font_pill = create_ctrl(
        state,
        hwnd,
        "BUTTON",
        "字体",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        554,
        18,
        90,
        26,
        ID_BTN_CYCLE_FONT,
        false,
    );

    // Bottom Navigation Buttons
    state.btn_back = create_ctrl(
        state,
        hwnd,
        "BUTTON",
        "< 上一步",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        22,
        432,
        98,
        32,
        ID_BTN_BACK,
        false,
    );
    state.btn_next = create_ctrl(
        state,
        hwnd,
        "BUTTON",
        "下一步 >",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        426,
        432,
        112,
        32,
        ID_BTN_NEXT,
        false,
    );
    state.btn_cancel = create_ctrl(
        state,
        hwnd,
        "BUTTON",
        "取消",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        548,
        432,
        94,
        32,
        ID_BTN_CANCEL,
        false,
    );

    // Page 0: Welcome
    let p0_h1 = create_ctrl(
        state,
        hwnd,
        "STATIC",
        &format!("欢迎安装 {}", app_name),
        WS_CHILD,
        46,
        134,
        572,
        30,
        0,
        false,
    );
    SendMessageW(p0_h1, WM_SETFONT, state.font_title as usize, 1);
    let p0_ver = create_ctrl(
        state,
        hwnd,
        "STATIC",
        &format!("版本 {}    ·    发布者：{}", app_ver, publisher),
        WS_CHILD,
        46,
        172,
        572,
        24,
        0,
        false,
    );
    let size_display = format_bytes_human(state.config.total_uncompressed_size);
    let p0_desc = create_ctrl(
        state,
        hwnd,
        "STATIC",
        &format!(
            "本向导将在您的计算机上安装 {}，共计 {} 个文件（约 {}）。\n\n\
             点击“下一步”继续，或者通过右上角按钮随时切换向导主题与字体。",
            app_name,
            state.config.files_meta.len(),
            size_display,
        ),
        WS_CHILD,
        46,
        212,
        572,
        72,
        0,
        false,
    );
    state.page_controls[0] = vec![p0_h1, p0_ver, p0_desc];

    // Page 1: License
    let p1_lbl = create_ctrl(
        state,
        hwnd,
        "STATIC",
        "请仔细阅读以下最终用户许可协议，必须接受条款才可继续：",
        WS_CHILD,
        44,
        128,
        576,
        22,
        0,
        false,
    );
    let license_crlf = state
        .config
        .setup
        .license_text
        .replace("\r\n", "\n")
        .replace('\n', "\r\n");
    state.page_frames[1].push(InputFrame {
        x: 44,
        y: 156,
        w: 576,
        h: 196,
    });
    let p1_edit = create_ctrl(
        state,
        hwnd,
        "EDIT",
        &license_crlf,
        WS_CHILD
            | WS_VSCROLL
            | WS_TABSTOP
            | ES_MULTILINE as u32
            | ES_READONLY as u32
            | ES_AUTOVSCROLL as u32,
        54,
        164,
        556,
        180,
        0,
        true,
    );
    state.radio_accept = create_ctrl(
        state,
        hwnd,
        "BUTTON",
        "我接受上述许可协议(&A)",
        WS_CHILD | WS_GROUP | WS_TABSTOP | BS_AUTORADIOBUTTON as u32,
        44,
        366,
        240,
        24,
        ID_RADIO_ACCEPT,
        false,
    );
    state.radio_decline = create_ctrl(
        state,
        hwnd,
        "BUTTON",
        "我不接受协议(&D)",
        WS_CHILD | WS_TABSTOP | BS_AUTORADIOBUTTON as u32,
        304,
        366,
        240,
        24,
        ID_RADIO_DECLINE,
        false,
    );
    SendMessageW(state.radio_decline, BM_SETCHECK, BST_CHECKED, 0);
    state.page_controls[1] = vec![p1_lbl, p1_edit, state.radio_accept, state.radio_decline];

    // Page 2: Directory
    let p2_lbl = create_ctrl(
        state,
        hwnd,
        "STATIC",
        &format!("安装程序将把 {} 部署到以下目标文件夹：", app_name),
        WS_CHILD,
        44,
        136,
        576,
        24,
        0,
        false,
    );
    let default_dir = expand_constants(&state.config.setup.default_dir_name, None, &app_name);
    state.page_frames[2].push(InputFrame {
        x: 44,
        y: 170,
        w: 468,
        h: 34,
    });
    state.edit_dir = create_ctrl(
        state,
        hwnd,
        "EDIT",
        &default_dir,
        WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32,
        54,
        177,
        448,
        20,
        ID_EDIT_DIR,
        false,
    );
    let p2_browse = create_ctrl(
        state,
        hwnd,
        "BUTTON",
        "浏览...",
        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
        524,
        170,
        96,
        34,
        ID_BTN_BROWSE,
        false,
    );
    let p2_hint = create_ctrl(
        state,
        hwnd,
        "STATIC",
        "确认安装路径无误后点击“立即安装”。您可随时点击“浏览...”更改安装磁盘。",
        WS_CHILD,
        44,
        224,
        576,
        36,
        0,
        false,
    );
    state.lbl_space = create_ctrl(
        state,
        hwnd,
        "STATIC",
        "",
        WS_CHILD,
        44,
        274,
        576,
        24,
        0,
        false,
    );
    refresh_disk_space(state);
    state.page_controls[2] = vec![p2_lbl, state.edit_dir, p2_browse, p2_hint, state.lbl_space];

    // Page 3: Progress
    state.lbl_status = create_ctrl(
        state,
        hwnd,
        "STATIC",
        "正在准备解压文件...",
        WS_CHILD,
        44,
        130,
        576,
        22,
        0,
        false,
    );
    state.page_frames[3].push(InputFrame {
        x: 44,
        y: 190,
        w: 576,
        h: 196,
    });
    state.edit_log = create_ctrl(
        state,
        hwnd,
        "EDIT",
        "",
        WS_CHILD | WS_VSCROLL | ES_MULTILINE as u32 | ES_READONLY as u32 | ES_AUTOVSCROLL as u32,
        54,
        198,
        556,
        180,
        0,
        true,
    );
    state.page_controls[3] = vec![state.lbl_status, state.edit_log];

    // Page 4: Finish
    let p4_h1 = create_ctrl(
        state,
        hwnd,
        "STATIC",
        &format!("{} 安装已成功完成！", app_name),
        WS_CHILD,
        94,
        138,
        520,
        30,
        0,
        false,
    );
    SendMessageW(p4_h1, WM_SETFONT, state.font_title as usize, 1);
    let p4_desc = create_ctrl(
        state,
        hwnd,
        "STATIC",
        "所有应用文件、注册表项与快速自删除卸载器 (unins000.exe) 均已正确写入。",
        WS_CHILD,
        46,
        194,
        572,
        40,
        0,
        false,
    );
    state.chk_desktop = create_ctrl(
        state,
        hwnd,
        "BUTTON",
        "在桌面创建应用快捷方式",
        WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        46,
        252,
        340,
        24,
        ID_CHK_DESKTOP,
        false,
    );
    SendMessageW(state.chk_desktop, BM_SETCHECK, BST_CHECKED, 0);
    state.chk_launch = create_ctrl(
        state,
        hwnd,
        "BUTTON",
        &format!("关闭向导后立即启动 {}", app_name),
        WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        46,
        288,
        340,
        24,
        ID_CHK_LAUNCH,
        false,
    );
    SendMessageW(state.chk_launch, BM_SETCHECK, 0, 0);
    state.page_controls[4] = vec![p4_h1, p4_desc, state.chk_desktop, state.chk_launch];
}

unsafe fn show_page(hwnd: HWND, state: &mut WizardState, page: usize) {
    state.current_page = page;
    for (idx, ctrls) in state.page_controls.iter().enumerate() {
        let cmd = if idx == page { SW_SHOW } else { SW_HIDE };
        for &c in ctrls {
            ShowWindow(c, cmd);
        }
    }

    match page {
        0 => {
            EnableWindow(state.btn_back, 0);
            EnableWindow(state.btn_next, 1);
            EnableWindow(state.btn_cancel, 1);
            set_window_text(state.btn_next, "下一步 >");
        }
        1 => {
            EnableWindow(state.btn_back, 1);
            let accepted =
                SendMessageW(state.radio_accept, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
            EnableWindow(state.btn_next, if accepted { 1 } else { 0 });
            EnableWindow(state.btn_cancel, 1);
            set_window_text(state.btn_next, "下一步 >");
        }
        2 => {
            EnableWindow(state.btn_back, 1);
            EnableWindow(state.btn_next, 1);
            EnableWindow(state.btn_cancel, 1);
            set_window_text(state.btn_next, "立即安装 >");
            refresh_disk_space(state);
        }
        3 => {
            EnableWindow(state.btn_back, 0);
            EnableWindow(state.btn_next, 0);
            EnableWindow(state.btn_cancel, 0);
            set_window_text(state.btn_next, "正在安装...");
        }
        _ => {
            EnableWindow(state.btn_back, 0);
            EnableWindow(state.btn_next, 1);
            EnableWindow(state.btn_cancel, 0);
            set_window_text(state.btn_next, "完成");
        }
    }

    InvalidateRect(hwnd, null(), 0);
}

unsafe fn refresh_disk_space(state: &WizardState) {
    let dir_txt = get_window_text(state.edit_dir);
    let required_mb = (state.config.total_uncompressed_size as f64) / (1024.0 * 1024.0);
    let text = match query_free_disk_mb(&dir_txt) {
        Some(free_mb) => format!(
            "所需磁盘空间：{:.2} MB    ·    目标驱动器可用空间：{} MB",
            required_mb, free_mb
        ),
        None => format!("所需磁盘空间：{:.2} MB", required_mb),
    };
    set_window_text(state.lbl_space, &text);
}

unsafe fn handle_command(hwnd: HWND, state: &mut WizardState, id: usize, code: u32) {
    match id {
        ID_BTN_CYCLE_THEME => {
            let cur = UiThemePreset::ALL
                .iter()
                .position(|&t| t == state.appearance.theme)
                .unwrap_or(0);
            state.appearance.theme = UiThemePreset::ALL[(cur + 1) % UiThemePreset::ALL.len()];
            state.rebuild_theme(hwnd);
        }
        ID_BTN_CYCLE_FONT => {
            let cur = UiFontPreset::ALL
                .iter()
                .position(|&f| f == state.appearance.font)
                .unwrap_or(0);
            state.appearance.font = UiFontPreset::ALL[(cur + 1) % UiFontPreset::ALL.len()];
            state.rebuild_theme(hwnd);
        }
        ID_BTN_BACK => {
            if state.current_page > 0 && state.current_page < 3 {
                show_page(hwnd, state, state.current_page - 1);
            }
        }
        ID_BTN_NEXT => match state.current_page {
            0 | 1 => show_page(hwnd, state, state.current_page + 1),
            2 => {
                let target_dir = get_window_text(state.edit_dir).trim().to_string();
                if target_dir.is_empty() {
                    msg_box(hwnd, "提示", "请输入或选择有效的安装目录！", MB_OK | MB_ICONERROR);
                    return;
                }
                show_page(hwnd, state, 3);
                start_install_worker(hwnd, state, PathBuf::from(target_dir));
            }
            4 => {
                finish_wizard(hwnd, state);
            }
            _ => {}
        },
        ID_BTN_CANCEL => {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
        ID_RADIO_ACCEPT | ID_RADIO_DECLINE => {
            if state.current_page == 1 {
                let accepted =
                    SendMessageW(state.radio_accept, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                EnableWindow(state.btn_next, if accepted { 1 } else { 0 });
            }
        }
        ID_BTN_BROWSE => {
            if let Some(chosen) = pick_folder(hwnd, "选择安装目录") {
                set_window_text(state.edit_dir, &chosen);
                refresh_disk_space(state);
            }
        }
        ID_EDIT_DIR if code == EN_CHANGE => {
            refresh_disk_space(state);
        }
        _ => {}
    }
}

unsafe fn start_install_worker(hwnd: HWND, state: &WizardState, install_dir: PathBuf) {
    let hwnd_val = hwnd as isize;
    let self_exe = state.self_exe.clone();
    let footer = state.footer;
    let config = state.config.clone();

    thread::spawn(move || {
        let target_hwnd = hwnd_val as HWND;
        let result = perform_installation(
            &self_exe,
            &footer,
            &config,
            &install_dir,
            false,
            |curr, total, rel_path| {
                let payload = Box::new(ProgressMsg {
                    curr,
                    total,
                    rel_path: rel_path.to_string(),
                });
                PostMessageW(target_hwnd, WM_APP_PROGRESS, 0, Box::into_raw(payload) as isize);
            },
        );

        match result {
            Ok(outcome) => {
                let boxed = Box::new(outcome);
                PostMessageW(target_hwnd, WM_APP_DONE, 0, Box::into_raw(boxed) as isize);
            }
            Err(err) => {
                let boxed = Box::new(format!("{:#}", err));
                PostMessageW(target_hwnd, WM_APP_ERROR, 0, Box::into_raw(boxed) as isize);
            }
        }
    });
}

unsafe fn finish_wizard(hwnd: HWND, state: &mut WizardState) {
    let want_desktop = SendMessageW(state.chk_desktop, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    let want_launch = SendMessageW(state.chk_launch, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;

    if let Some(ref mut outcome) = state.outcome {
        if want_desktop {
            let _ =
                update_desktop_shortcuts_and_manifest(&state.self_exe, &state.config, outcome);
        }
        if want_launch {
            if let Some(ref exe) = outcome.primary_exe {
                shell_execute_open(exe, &outcome.install_dir);
            }
        }
    }
    DestroyWindow(hwnd);
}

unsafe fn append_log(edit_hwnd: HWND, line: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW;
    let len = GetWindowTextLengthW(edit_hwnd) as usize;
    const EM_SETSEL: u32 = 0x00B1;
    const EM_REPLACESEL: u32 = 0x00C2;
    SendMessageW(edit_hwnd, EM_SETSEL, len, len as isize);
    let w_line = to_wide(line);
    SendMessageW(edit_hwnd, EM_REPLACESEL, 0, w_line.as_ptr() as isize);
}

fn format_bytes_human(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}
