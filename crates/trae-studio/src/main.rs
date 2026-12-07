#![windows_subsystem = "windows"]

mod win32_dlg;

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::thread;
use trae_core::theme::{
    AppearanceConfig, Rgb, ThemePalette, UiAccentChoice, UiFontPreset, UiFontScale, UiThemePreset,
};
use trae_core::win32_ui::{
    apply_control_theme, apply_dark_menu_preference, apply_dwm_chrome, create_cleartype_font,
    draw_forgepack_emblem, fill_circle_aa, fill_round_rect_aa, int_resource,
    paint_double_buffered, paint_owner_button, to_wide, GdiPlusGuard, OwnerButtonStyle,
};
use trae_core::{
    default_license_text, BuildReport, FileEntry, IconEntry, InstallerBuilder, IssParser,
    SetupScript,
};
use win32_dlg::{
    get_text, lv_add_row, lv_apply_palette, lv_clear, lv_delete_row, lv_get_selected_index,
    lv_insert_column, msg_box, open_file_dialog, pick_folder, save_file_dialog, set_text,
    show_popup_selector,
};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect,
    SelectObject, SetBkColor, SetBkMode, SetTextColor, HBRUSH, HDC, HFONT, PAINTSTRUCT,
    TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, DRAWITEMSTRUCT, ICC_LISTVIEW_CLASSES, ICC_STANDARD_CLASSES,
    INITCOMMONCONTROLSEX, LVS_EX_FULLROWSELECT, LVS_REPORT, LVS_SHOWSELALWAYS, LVS_SINGLESEL,
    LVM_SETEXTENDEDLISTVIEWSTYLE, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED, WC_LISTVIEWW,
};
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, IsDialogMessageW, LoadCursorW, LoadIconW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_OWNERDRAW, CS_HREDRAW,
    CS_VREDRAW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, GWLP_USERDATA, IDC_ARROW, IDYES,
    MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MSG, SM_CXSCREEN,
    SM_CYSCREEN, SW_HIDE, SW_SHOW, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN,
    WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM,
    WM_ERASEBKGND, WM_PAINT, WM_SETFONT, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_HSCROLL,
    WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const WIN_W: i32 = 1096;
const WIN_H: i32 = 758;
const CLIENT_W: i32 = 1080;
const CLIENT_H: i32 = 720;
const SIDEBAR_W: i32 = 236;
const HEADER_H: i32 = 72;
const STATUS_Y: i32 = 678;

const ID_BTN_QUICK_BUILD: usize = 2001;
const ID_BTN_SMART_IMPORT: usize = 2002;
const ID_BTN_OPEN_SCRIPT: usize = 2003;
const ID_BTN_SAVE_SCRIPT: usize = 2004;
const ID_BTN_TEMPLATE: usize = 2005;

const ID_NAV_BASE: usize = 2010;
const NAV_COUNT: usize = 6;

const ID_CMB_THEME: usize = 2030;
const ID_CMB_ACCENT: usize = 2031;
const ID_CMB_FONT: usize = 2032;
const ID_BTN_SCALE_0: usize = 2033;
const ID_BTN_SCALE_1: usize = 2034;
const ID_BTN_SCALE_2: usize = 2035;

// Tab 0: General
const ID_BTN_BROWSE_OUT: usize = 2101;

// Tab 1: Packaging, DiskSpanning & Branding
const ID_CMB_COMPRESSION: usize = 2150;
const ID_CHK_SPANNING: usize = 2151;
const ID_CMB_PRIVILEGES: usize = 2152;
const ID_BTN_BROWSE_ICON: usize = 2153;
const ID_CMB_WIZ_THEME: usize = 2154;
const ID_CMB_WIZ_ACCENT: usize = 2155;
const ID_CMB_WIZ_FONT: usize = 2156;
const ID_BTN_SYNC_WIZ_THEME: usize = 2157;

// Tab 2: Files
const ID_BTN_ADD_FILE: usize = 2201;
const ID_BTN_ADD_DIR: usize = 2202;
const ID_BTN_REM_FILE: usize = 2203;
const ID_BTN_CLR_FILES: usize = 2204;

// Tab 3: License
const ID_BTN_LOAD_LIC: usize = 2301;
const ID_BTN_RESET_LIC: usize = 2302;

// Tab 4: Icons
const ID_BTN_ADD_ICON: usize = 2401;
const ID_BTN_AUTO_ICONS: usize = 2402;
const ID_BTN_REM_ICON: usize = 2403;
const ID_BTN_CLR_ICONS: usize = 2404;

const WM_APP_BUILD_OK: u32 = WM_APP + 1;
const WM_APP_BUILD_ERR: u32 = WM_APP + 2;

const BST_CHECKED: usize = 1;
const OPAQUE_MODE: i32 = 2;

const NAV_LABELS: [&str; NAV_COUNT] = [
    "基本设置 · 应用标识",
    "压缩分卷 · 品牌签名",
    "文件管理 · 目录清单",
    "许可协议 · 声明文本",
    "快捷方式 · 桌面图标",
    "ISS 脚本 · 双向同步",
];

const SECTION_HEADINGS: [(&str, &str); NAV_COUNT] = [
    ("项目概览与基本设置", "配置软件名称、版本号、安装路径与输出文件"),
    ("压缩算法、10GB+ 分卷与向导皮肤", "固实压缩 / 多卷分片 / 自定义图标 / 向导默认皮肤"),
    ("文件管理与打包清单", "添加文件或文件夹，自动映射目标目录与重命名"),
    ("最终用户许可协议 (EULA)", "向导第 2 步许可条款，支持导入纯文本与恢复模板"),
    ("开始菜单与桌面快捷方式", "一键生成或编辑桌面快捷方式与启动参数"),
    ("Inno Setup (.iss) 双向同步", "直接编辑脚本源码，切换页面或保存时自动同步"),
];

const COMPRESSION_OPTIONS: [(&str, &str); 5] = [
    ("zlib/6", "zlib/6 — 均衡推荐（构建/解压双快）"),
    ("zlib/9", "zlib/9 — Zlib 极限压缩"),
    ("brotli/4", "brotli/4 — 极速高密固实压缩"),
    ("brotli/9", "brotli/9 — Brotli 极限最小体积"),
    ("store", "store — 零压缩极速直通（适合大模型/音视频）"),
];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct PersistedStudioUi {
    appearance: AppearanceConfig,
}

fn config_file_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("ForgePack").join("studio_ui.json"))
}

fn load_appearance() -> AppearanceConfig {
    let Some(path) = config_file_path() else {
        return AppearanceConfig::default();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return AppearanceConfig::default();
    };
    serde_json::from_str::<PersistedStudioUi>(&raw)
        .map(|p| p.appearance)
        .unwrap_or_default()
}

fn save_appearance(cfg: AppearanceConfig) {
    let Some(path) = config_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&PersistedStudioUi { appearance: cfg }) {
        let _ = fs::write(path, json);
    }
}

struct InputBoxFrame {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

struct StudioState {
    script: SetupScript,
    current_script_path: Option<PathBuf>,
    current_tab: usize,
    is_building: bool,
    appearance: AppearanceConfig,
    palette: ThemePalette,

    font_normal: HFONT,
    font_bold: HFONT,
    font_heading: HFONT,
    font_small: HFONT,
    font_mono: HFONT,

    brush_canvas: HBRUSH,
    brush_sidebar: HBRUSH,
    brush_card: HBRUSH,
    brush_input: HBRUSH,

    nav_buttons: [HWND; NAV_COUNT],
    scale_buttons: [HWND; 3],
    all_themed_controls: Vec<HWND>,
    all_mono_controls: Vec<HWND>,
    input_frames: [Vec<InputBoxFrame>; NAV_COUNT],
    tab_pages: [Vec<HWND>; NAV_COUNT],

    lbl_status: HWND,
    lbl_appearance_hint: HWND,
    btn_build: HWND,

    cmb_theme: HWND,
    cmb_accent: HWND,
    cmb_font: HWND,

    // Tab 0: Setup
    edit_app_name: HWND,
    edit_app_ver: HWND,
    edit_publisher: HWND,
    edit_website: HWND,
    edit_default_dir: HWND,
    edit_default_group: HWND,
    edit_unins_icon: HWND,
    edit_out_dir: HWND,
    edit_out_name: HWND,

    // Tab 1: Packaging & Branding
    cmb_compression: HWND,
    sel_compression: usize,
    chk_spanning: HWND,
    edit_slice_size: HWND,
    cmb_privileges: HWND,
    sel_privileges: usize,
    edit_setup_icon: HWND,
    edit_sign_tool: HWND,
    cmb_wiz_theme: HWND,
    sel_wiz_theme: usize,
    cmb_wiz_accent: HWND,
    sel_wiz_accent: usize,
    cmb_wiz_font: HWND,
    sel_wiz_font: usize,

    // Tab 2: Files
    lv_files: HWND,

    // Tab 3: License
    edit_license: HWND,

    // Tab 4: Icons
    lv_icons: HWND,
    edit_icon_name: HWND,
    edit_icon_target: HWND,

    // Tab 5: ISS Source
    edit_iss_source: HWND,
}

impl StudioState {
    fn rebuild_theme_resources(&mut self, hwnd: HWND) {
        self.palette = self.appearance.resolved_palette();
        let pal = self.palette;

        unsafe {
            DeleteObject(self.brush_canvas as _);
            DeleteObject(self.brush_sidebar as _);
            DeleteObject(self.brush_card as _);
            DeleteObject(self.brush_input as _);

            self.brush_canvas = CreateSolidBrush(pal.canvas_bg.colorref());
            self.brush_sidebar = CreateSolidBrush(pal.sidebar_bg.colorref());
            self.brush_card = CreateSolidBrush(pal.card_bg.colorref());
            self.brush_input = CreateSolidBrush(pal.input_bg.colorref());

            DeleteObject(self.font_normal as _);
            DeleteObject(self.font_bold as _);
            DeleteObject(self.font_heading as _);
            DeleteObject(self.font_small as _);
            DeleteObject(self.font_mono as _);

            let pt = self.appearance.scale.body_pt();
            let ui_faces = self.appearance.font.ui_face_candidates();
            let mono_faces = self.appearance.font.mono_face_candidates();

            self.font_normal = create_cleartype_font(ui_faces, pt, false);
            self.font_bold = create_cleartype_font(ui_faces, pt, true);
            self.font_heading = create_cleartype_font(ui_faces, pt + 4, true);
            self.font_small = create_cleartype_font(ui_faces, (pt - 1).max(8), false);
            self.font_mono = create_cleartype_font(mono_faces, pt, false);

            apply_dwm_chrome(hwnd, &pal);
            apply_dark_menu_preference(pal.is_dark);

            for &h in &self.all_themed_controls {
                if !h.is_null() {
                    SendMessageW(h, WM_SETFONT, self.font_normal as usize, 0);
                    apply_control_theme(h, pal.is_dark);
                }
            }
            for &h in &self.all_mono_controls {
                if !h.is_null() {
                    SendMessageW(h, WM_SETFONT, self.font_mono as usize, 0);
                    apply_control_theme(h, pal.is_dark);
                }
            }
            if !self.btn_build.is_null() {
                SendMessageW(self.btn_build, WM_SETFONT, self.font_bold as usize, 0);
            }
            if !self.lbl_status.is_null() {
                SendMessageW(self.lbl_status, WM_SETFONT, self.font_small as usize, 0);
            }
            if !self.lbl_appearance_hint.is_null() {
                SendMessageW(self.lbl_appearance_hint, WM_SETFONT, self.font_small as usize, 0);
            }
            if !self.lv_files.is_null() {
                lv_apply_palette(self.lv_files, pal.input_bg, pal.text_primary, pal.is_dark);
            }
            if !self.lv_icons.is_null() {
                lv_apply_palette(self.lv_icons, pal.input_bg, pal.text_primary, pal.is_dark);
            }
            InvalidateRect(hwnd, null(), 1);
        }
        save_appearance(self.appearance);
    }
}

fn default_studio_script() -> SetupScript {
    let mut s = SetupScript::default();
    if let Some(userprofile) = std::env::var_os("USERPROFILE") {
        let desktop = PathBuf::from(userprofile).join("Desktop");
        s.setup.output_dir = desktop.to_string_lossy().into_owned();
    } else {
        s.setup.output_dir = "output".to_string();
    }
    s.setup.compression = "zlib/6".to_string();
    s.setup.setup_theme = UiThemePreset::LinearCharcoal.key().to_string();
    s.setup.setup_accent = UiAccentChoice::ThemeDefault.key().to_string();
    s.setup.setup_font = UiFontPreset::ModernYaHei.key().to_string();
    s
}

fn main() {
    let _gdip = GdiPlusGuard::init();
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES | ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&icc);

        let hinstance = GetModuleHandleW(null());
        let cls_name = to_wide("ForgePackStudioV3Class");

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
            lpszClassName: cls_name.as_ptr(),
            hIconSm: app_icon,
        };
        RegisterClassExW(&wc);

        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = ((sw - WIN_W) / 2).max(0);
        let y = ((sh - WIN_H) / 2).max(0);

        let appearance = load_appearance();
        let palette = appearance.resolved_palette();
        let pt = appearance.scale.body_pt();
        let ui_faces = appearance.font.ui_face_candidates();
        let mono_faces = appearance.font.mono_face_candidates();

        let state = Box::new(StudioState {
            script: default_studio_script(),
            current_script_path: None,
            current_tab: 0,
            is_building: false,
            appearance,
            palette,
            font_normal: create_cleartype_font(ui_faces, pt, false),
            font_bold: create_cleartype_font(ui_faces, pt, true),
            font_heading: create_cleartype_font(ui_faces, pt + 4, true),
            font_small: create_cleartype_font(ui_faces, (pt - 1).max(8), false),
            font_mono: create_cleartype_font(mono_faces, pt, false),
            brush_canvas: CreateSolidBrush(palette.canvas_bg.colorref()),
            brush_sidebar: CreateSolidBrush(palette.sidebar_bg.colorref()),
            brush_card: CreateSolidBrush(palette.card_bg.colorref()),
            brush_input: CreateSolidBrush(palette.input_bg.colorref()),
            nav_buttons: [null_mut(); NAV_COUNT],
            scale_buttons: [null_mut(); 3],
            all_themed_controls: Vec::new(),
            all_mono_controls: Vec::new(),
            input_frames: Default::default(),
            tab_pages: Default::default(),
            lbl_status: null_mut(),
            lbl_appearance_hint: null_mut(),
            btn_build: null_mut(),
            cmb_theme: null_mut(),
            cmb_accent: null_mut(),
            cmb_font: null_mut(),
            edit_app_name: null_mut(),
            edit_app_ver: null_mut(),
            edit_publisher: null_mut(),
            edit_website: null_mut(),
            edit_default_dir: null_mut(),
            edit_default_group: null_mut(),
            edit_unins_icon: null_mut(),
            edit_out_dir: null_mut(),
            edit_out_name: null_mut(),
            cmb_compression: null_mut(),
            sel_compression: 0,
            chk_spanning: null_mut(),
            edit_slice_size: null_mut(),
            cmb_privileges: null_mut(),
            sel_privileges: 0,
            edit_setup_icon: null_mut(),
            edit_sign_tool: null_mut(),
            cmb_wiz_theme: null_mut(),
            sel_wiz_theme: 0,
            cmb_wiz_accent: null_mut(),
            sel_wiz_accent: 0,
            cmb_wiz_font: null_mut(),
            sel_wiz_font: 0,
            lv_files: null_mut(),
            edit_license: null_mut(),
            lv_icons: null_mut(),
            edit_icon_name: null_mut(),
            edit_icon_target: null_mut(),
            edit_iss_source: null_mut(),
        });
        let state_ptr = Box::into_raw(state);

        let title = to_wide("ForgePack Studio v3.1 — 原生安装包可视化工作台");
        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            title.as_ptr(),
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
            return;
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
        let state_ptr = cs.lpCreateParams as *mut StudioState;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        let st = &mut *state_ptr;
        apply_dwm_chrome(hwnd, &st.palette);
        build_ui(hwnd, st);
        st.rebuild_theme_resources(hwnd);
        sync_model_to_ui(st);
        switch_tab(hwnd, st, 0);
        return 0;
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut StudioState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_double_buffered(hwnd, hdc, |mem_dc, w, h| {
                paint_chrome(mem_dc, w, h, state);
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, state.palette.text_primary.colorref());
            SetBkColor(hdc, state.palette.input_bg.colorref());
            state.brush_input as isize
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            let ctrl_hwnd = lparam as HWND;
            if ctrl_hwnd == state.lbl_status {
                SetTextColor(hdc, state.palette.text_secondary.colorref());
                SetBkColor(hdc, state.palette.sidebar_bg.colorref());
                SetBkMode(hdc, OPAQUE_MODE);
                state.brush_sidebar as isize
            } else if ctrl_hwnd == state.lbl_appearance_hint {
                SetTextColor(hdc, state.palette.text_muted.colorref());
                SetBkColor(hdc, state.palette.card_bg.colorref());
                SetBkMode(hdc, OPAQUE_MODE);
                state.brush_card as isize
            } else {
                SetTextColor(hdc, state.palette.text_secondary.colorref());
                SetBkColor(hdc, state.palette.card_bg.colorref());
                SetBkMode(hdc, OPAQUE_MODE);
                state.brush_card as isize
            }
        }
        WM_DRAWITEM => {
            let dis = &*(lparam as *const DRAWITEMSTRUCT);
            handle_draw_item(dis, state);
            1
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            handle_command(hwnd, state, id);
            0
        }
        WM_APP_BUILD_OK => {
            let report = Box::from_raw(lparam as *mut BuildReport);
            state.is_building = false;
            EnableWindow(state.btn_build, 1);
            set_text(
                state.lbl_status,
                &format!("构建成功：{}", report.output_path.display()),
            );
            let vol_info = if report.volumes.is_empty() {
                "单文件自解压模式".to_string()
            } else {
                format!("多卷分片模式（共 {} 个 .bin 卷）", report.volumes.len())
            };
            msg_box(
                hwnd,
                "生成成功",
                &format!(
                    "安装包构建完成！\n\n\
                     输出路径：{}\n\
                     封装模式：{}\n\
                     压缩算法：{:?}\n\
                     打包文件数：{}\n\
                     原始体积：{:.2} MB\n\
                     压缩后载荷：{:.2} MB\n\
                     引导 EXE 大小：{:.2} MB",
                    report.output_path.display(),
                    vol_info,
                    report.compression_method,
                    report.file_count,
                    report.uncompressed_size as f64 / (1024.0 * 1024.0),
                    report.compressed_size as f64 / (1024.0 * 1024.0),
                    report.total_exe_size as f64 / (1024.0 * 1024.0),
                ),
                MB_OK | MB_ICONINFORMATION,
            );
            0
        }
        WM_APP_BUILD_ERR => {
            let err_str = Box::from_raw(lparam as *mut String);
            state.is_building = false;
            EnableWindow(state.btn_build, 1);
            set_text(state.lbl_status, "构建失败");
            msg_box(hwnd, "生成失败", &err_str, MB_OK | MB_ICONERROR);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            DeleteObject(state.font_normal as _);
            DeleteObject(state.font_bold as _);
            DeleteObject(state.font_heading as _);
            DeleteObject(state.font_small as _);
            DeleteObject(state.font_mono as _);
            DeleteObject(state.brush_canvas as _);
            DeleteObject(state.brush_sidebar as _);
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

unsafe fn paint_card(hdc: HDC, x: i32, y: i32, w: i32, h: i32, title: &str, state: &StudioState) {
    let pal = &state.palette;
    fill_round_rect_aa(hdc, x, y, w, h, 10.0, pal.card_bg, 255, Some((pal.border, 1.0)));

    let old_font = SelectObject(hdc, state.font_bold as _);
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, pal.accent.blend(pal.text_primary, 25, 100).colorref());
    let wt = to_wide(title);
    let mut tr = RECT {
        left: x + 18,
        top: y + 12,
        right: x + w - 18,
        bottom: y + 36,
    };
    DrawTextW(hdc, wt.as_ptr(), -1, &mut tr, 0);
    SelectObject(hdc, old_font);

    draw_rect_solid(hdc, x + 16, y + 38, x + w - 16, y + 39, pal.border);
}

unsafe fn paint_chrome(hdc: HDC, w: i32, h: i32, state: &StudioState) {
    let pal = &state.palette;
    let cw = w.max(CLIENT_W);
    let ch = h.max(CLIENT_H);

    // Canvas & Sidebar & Header & Status surfaces
    draw_rect_solid(hdc, 0, 0, cw, ch, pal.canvas_bg);
    draw_rect_solid(hdc, 0, 0, SIDEBAR_W, ch, pal.sidebar_bg);
    draw_rect_solid(hdc, SIDEBAR_W, 0, cw, HEADER_H, pal.header_bg);
    draw_rect_solid(hdc, SIDEBAR_W, STATUS_Y, cw, ch, pal.sidebar_bg);

    // 1px dividers
    draw_rect_solid(hdc, SIDEBAR_W, 0, SIDEBAR_W + 1, ch, pal.border);
    draw_rect_solid(hdc, SIDEBAR_W, HEADER_H, cw, HEADER_H + 1, pal.border);
    draw_rect_solid(hdc, SIDEBAR_W, STATUS_Y, cw, STATUS_Y + 1, pal.border);

    // Brand block
    draw_forgepack_emblem(hdc, 20, 20, 38, pal);
    SetBkMode(hdc, TRANSPARENT as i32);
    let old_font = SelectObject(hdc, state.font_bold as _);
    SetTextColor(hdc, pal.text_primary.colorref());
    let wt = to_wide("ForgePack Studio");
    let mut br_rc = RECT {
        left: 68,
        top: 20,
        right: 224,
        bottom: 42,
    };
    DrawTextW(hdc, wt.as_ptr(), -1, &mut br_rc, 0);

    SelectObject(hdc, state.font_small as _);
    SetTextColor(hdc, pal.text_muted.colorref());
    let ws = to_wide("v3.1.0 · Rust Native");
    let mut sub_rc = RECT {
        left: 68,
        top: 43,
        right: 224,
        bottom: 62,
    };
    DrawTextW(hdc, ws.as_ptr(), -1, &mut sub_rc, 0);

    // Appearance card in left sidebar
    paint_card(hdc, 12, 368, 212, 338, "外观与字体定制", state);

    // Section heading + subtitle in top header
    let (heading, subtitle) = SECTION_HEADINGS[state.current_tab.min(NAV_COUNT - 1)];
    SelectObject(hdc, state.font_heading as _);
    SetTextColor(hdc, pal.text_primary.colorref());
    let wh = to_wide(heading);
    let mut h_rc = RECT {
        left: SIDEBAR_W + 24,
        top: 13,
        right: 540,
        bottom: 40,
    };
    DrawTextW(hdc, wh.as_ptr(), -1, &mut h_rc, 0);

    SelectObject(hdc, state.font_small as _);
    SetTextColor(hdc, pal.text_muted.colorref());
    let wsub = to_wide(subtitle);
    let mut s_rc = RECT {
        left: SIDEBAR_W + 24,
        top: 41,
        right: 530,
        bottom: 64,
    };
    DrawTextW(hdc, wsub.as_ptr(), -1, &mut s_rc, 0);

    // Main tab cards
    match state.current_tab {
        0 => {
            paint_card(hdc, 256, 90, 804, 212, "应用标识与品牌信息", state);
            paint_card(hdc, 256, 318, 804, 340, "部署目录与编译输出目标", state);
        }
        1 => {
            paint_card(hdc, 256, 90, 804, 294, "流式压缩算法、10GB+ 多卷分片与代码签名", state);
            paint_card(hdc, 256, 400, 804, 258, "目标安装包 (Setup.exe) 默认向导外观配置", state);
        }
        2 => paint_card(hdc, 256, 90, 804, 568, "安装包文件与目录列表", state),
        3 => paint_card(hdc, 256, 90, 804, 568, "最终用户许可协议正文 (支持换行与实时同步)", state),
        4 => paint_card(hdc, 256, 90, 804, 568, "开始菜单与桌面快捷方式列表", state),
        _ => paint_card(hdc, 256, 90, 804, 568, "Inno Setup (.iss) 脚本源码（双向解析与生成）", state),
    }

    // Antialiased rounded input frames inside current tab
    for frame in &state.input_frames[state.current_tab.min(NAV_COUNT - 1)] {
        fill_round_rect_aa(
            hdc,
            frame.x,
            frame.y,
            frame.w,
            frame.h,
            7.0,
            pal.input_bg,
            255,
            Some((pal.border_strong, 1.0)),
        );
    }

    // Status indicator dot + active theme badge at bottom status bar
    let dot_col = if state.is_building { pal.warn } else { pal.ok };
    fill_circle_aa(hdc, (SIDEBAR_W + 22) as f32, (STATUS_Y + 21) as f32, 4.5, dot_col, None);

    let badge_text = format!(
        "当前皮肤: {} · {}",
        state.appearance.theme.short_label_zh(),
        state.appearance.scale.label_zh()
    );
    SelectObject(hdc, state.font_small as _);
    SetTextColor(hdc, pal.text_muted.colorref());
    let wb = to_wide(&badge_text);
    let mut b_rc = RECT {
        left: 780,
        top: STATUS_Y + 12,
        right: cw - 18,
        bottom: STATUS_Y + 34,
    };
    const DT_RIGHT: u32 = 0x02;
    DrawTextW(hdc, wb.as_ptr(), -1, &mut b_rc, DT_RIGHT);

    SelectObject(hdc, old_font);
}

unsafe fn handle_draw_item(dis: &DRAWITEMSTRUCT, state: &StudioState) {
    let pal = &state.palette;
    let id = dis.CtlID as usize;
    let pressed = (dis.itemState & ODS_SELECTED) != 0;
    let disabled = (dis.itemState & ODS_DISABLED) != 0;
    let focused = (dis.itemState & ODS_FOCUS) != 0;

    if (ID_NAV_BASE..ID_NAV_BASE + NAV_COUNT).contains(&id) {
        let idx = id - ID_NAV_BASE;
        let active = idx == state.current_tab;
        paint_owner_button(
            dis.hDC,
            dis.rcItem,
            NAV_LABELS[idx],
            if active { state.font_bold } else { state.font_normal },
            OwnerButtonStyle::SidebarTab { active },
            pal.sidebar_bg,
            pal,
            pressed,
            disabled,
            focused,
        );
        return;
    }

    if (ID_BTN_SCALE_0..=ID_BTN_SCALE_2).contains(&id) {
        let idx = id - ID_BTN_SCALE_0;
        let labels = ["紧凑", "标准", "舒适"];
        let active = UiFontScale::ALL[idx] == state.appearance.scale;
        paint_owner_button(
            dis.hDC,
            dis.rcItem,
            labels[idx],
            state.font_small,
            OwnerButtonStyle::Pill { active },
            pal.card_bg,
            pal,
            pressed,
            disabled,
            focused,
        );
        return;
    }

    let text = get_text(dis.hwndItem);
    let (style, bg_parent, font) = if id == ID_BTN_QUICK_BUILD {
        (OwnerButtonStyle::Primary, pal.header_bg, state.font_bold)
    } else if matches!(
        id,
        ID_CMB_THEME
            | ID_CMB_ACCENT
            | ID_CMB_FONT
            | ID_CMB_COMPRESSION
            | ID_CMB_PRIVILEGES
            | ID_CMB_WIZ_THEME
            | ID_CMB_WIZ_ACCENT
            | ID_CMB_WIZ_FONT
    ) {
        (OwnerButtonStyle::Dropdown, pal.card_bg, state.font_normal)
    } else if matches!(
        id,
        ID_BTN_OPEN_SCRIPT | ID_BTN_SAVE_SCRIPT | ID_BTN_TEMPLATE | ID_BTN_SMART_IMPORT
    ) {
        (OwnerButtonStyle::Secondary, pal.header_bg, state.font_normal)
    } else {
        (OwnerButtonStyle::Secondary, pal.card_bg, state.font_normal)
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
unsafe fn ctrl(
    state: &mut StudioState,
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
    let wc = to_wide(class);
    let wt = to_wide(text);
    let h_ctrl = CreateWindowExW(
        0,
        wc.as_ptr(),
        wt.as_ptr(),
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
    if !h_ctrl.is_null() {
        let f = if is_mono { state.font_mono } else { state.font_normal };
        SendMessageW(h_ctrl, WM_SETFONT, f as usize, 1);
        apply_control_theme(h_ctrl, state.palette.is_dark);
        if is_mono {
            state.all_mono_controls.push(h_ctrl);
        } else {
            state.all_themed_controls.push(h_ctrl);
        }
    }
    h_ctrl
}

#[allow(clippy::too_many_arguments)]
unsafe fn add_framed_field(
    state: &mut StudioState,
    parent: HWND,
    tab: usize,
    label: &str,
    lx: i32,
    ly: i32,
    lw: i32,
    ex: i32,
    ey: i32,
    ew: i32,
    eh: i32,
    is_mono: bool,
) -> (HWND, HWND) {
    let lbl = ctrl(
        state,
        parent,
        "STATIC",
        label,
        WS_CHILD,
        lx,
        ly,
        lw,
        22,
        0,
        false,
    );
    state.input_frames[tab].push(InputBoxFrame {
        x: ex,
        y: ey,
        w: ew,
        h: eh,
    });
    let edit = ctrl(
        state,
        parent,
        "EDIT",
        "",
        WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32,
        ex + 10,
        ey + ((eh - 20) / 2).max(4),
        ew - 20,
        20,
        0,
        is_mono,
    );
    (lbl, edit)
}

unsafe fn build_ui(hwnd: HWND, state: &mut StudioState) {
    // 1. Header Action Toolbar
    let action_y = 19;
    let action_h = 34;
    ctrl(
        state,
        hwnd,
        "BUTTON",
        "打开 .iss",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        544,
        action_y,
        88,
        action_h,
        ID_BTN_OPEN_SCRIPT,
        false,
    );
    ctrl(
        state,
        hwnd,
        "BUTTON",
        "保存 .iss",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        640,
        action_y,
        88,
        action_h,
        ID_BTN_SAVE_SCRIPT,
        false,
    );
    ctrl(
        state,
        hwnd,
        "BUTTON",
        "默认模板",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        736,
        action_y,
        88,
        action_h,
        ID_BTN_TEMPLATE,
        false,
    );
    ctrl(
        state,
        hwnd,
        "BUTTON",
        "导入文件夹",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        832,
        action_y,
        102,
        action_h,
        ID_BTN_SMART_IMPORT,
        false,
    );
    state.btn_build = ctrl(
        state,
        hwnd,
        "BUTTON",
        "生成安装包",
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        942,
        action_y,
        118,
        action_h,
        ID_BTN_QUICK_BUILD,
        false,
    );

    // 2. Left Sidebar Navigation Pills
    for (i, label) in NAV_LABELS.iter().enumerate() {
        state.nav_buttons[i] = ctrl(
            state,
            hwnd,
            "BUTTON",
            label,
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
            14,
            84 + (i as i32) * 44,
            208,
            38,
            ID_NAV_BASE + i,
            false,
        );
    }

    // 3. Left Sidebar Appearance Studio Controls
    ctrl(
        state,
        hwnd,
        "STATIC",
        "界面主题预设",
        WS_CHILD | WS_VISIBLE,
        28,
        416,
        180,
        18,
        0,
        false,
    );
    state.cmb_theme = ctrl(
        state,
        hwnd,
        "BUTTON",
        state.appearance.theme.short_label_zh(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        28,
        436,
        180,
        28,
        ID_CMB_THEME,
        false,
    );

    ctrl(
        state,
        hwnd,
        "STATIC",
        "品牌强调色",
        WS_CHILD | WS_VISIBLE,
        28,
        472,
        180,
        18,
        0,
        false,
    );
    state.cmb_accent = ctrl(
        state,
        hwnd,
        "BUTTON",
        state.appearance.accent.label_zh(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        28,
        492,
        180,
        28,
        ID_CMB_ACCENT,
        false,
    );

    ctrl(
        state,
        hwnd,
        "STATIC",
        "字体排版预设",
        WS_CHILD | WS_VISIBLE,
        28,
        528,
        180,
        18,
        0,
        false,
    );
    state.cmb_font = ctrl(
        state,
        hwnd,
        "BUTTON",
        state.appearance.font.label_zh(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        28,
        548,
        180,
        28,
        ID_CMB_FONT,
        false,
    );

    ctrl(
        state,
        hwnd,
        "STATIC",
        "字号密度",
        WS_CHILD | WS_VISIBLE,
        28,
        586,
        180,
        18,
        0,
        false,
    );
    for (i, id) in [ID_BTN_SCALE_0, ID_BTN_SCALE_1, ID_BTN_SCALE_2]
        .iter()
        .enumerate()
    {
        state.scale_buttons[i] = ctrl(
            state,
            hwnd,
            "BUTTON",
            "",
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
            28 + (i as i32) * 62,
            608,
            56,
            26,
            *id,
            false,
        );
    }

    state.lbl_appearance_hint = ctrl(
        state,
        hwnd,
        "STATIC",
        "8 套明暗皮肤 × 7 字体实时切换\n配置自动保存至用户目录",
        WS_CHILD | WS_VISIBLE,
        28,
        646,
        180,
        42,
        0,
        false,
    );

    // 4. Status Bar
    state.lbl_status = ctrl(
        state,
        hwnd,
        "STATIC",
        "就绪 — ForgePack v3.1.0 原生核心已加载",
        WS_CHILD | WS_VISIBLE,
        SIDEBAR_W + 34,
        STATUS_Y + 12,
        510,
        20,
        0,
        false,
    );

    // --- Tab 0: General Setup ---
    let (l_an, e_an) = add_framed_field(state, hwnd, 0, "软件名称：", 280, 152, 110, 280, 176, 460, 34, false);
    state.edit_app_name = e_an;
    let (l_av, e_av) = add_framed_field(state, hwnd, 0, "软件版本：", 766, 152, 110, 766, 176, 268, 34, false);
    state.edit_app_ver = e_av;
    let (l_pub, e_pub) = add_framed_field(state, hwnd, 0, "发布者 / 公司：", 280, 224, 130, 280, 248, 360, 34, false);
    state.edit_publisher = e_pub;
    let (l_web, e_web) = add_framed_field(state, hwnd, 0, "官方网站 URL：", 666, 224, 130, 666, 248, 368, 34, false);
    state.edit_website = e_web;

    let (l_dd, e_dd) = add_framed_field(state, hwnd, 0, "默认安装目录：", 280, 384, 125, 412, 378, 622, 34, false);
    state.edit_default_dir = e_dd;
    let (l_dg, e_dg) = add_framed_field(state, hwnd, 0, "开始菜单组：", 280, 438, 125, 412, 432, 622, 34, false);
    state.edit_default_group = e_dg;
    let (l_ui, e_ui) = add_framed_field(state, hwnd, 0, "卸载显示图标：", 280, 492, 125, 412, 486, 622, 34, false);
    state.edit_unins_icon = e_ui;
    let (l_od, e_od) = add_framed_field(state, hwnd, 0, "输出目录：", 280, 546, 125, 412, 540, 514, 34, false);
    state.edit_out_dir = e_od;
    let b_out = ctrl(
        state,
        hwnd,
        "BUTTON",
        "浏览...",
        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
        938,
        540,
        96,
        34,
        ID_BTN_BROWSE_OUT,
        false,
    );
    let (l_on, e_on) = add_framed_field(state, hwnd, 0, "输出文件名：", 280, 600, 125, 412, 594, 340, 34, false);
    state.edit_out_name = e_on;
    let l_on_hint = ctrl(
        state,
        hwnd,
        "STATIC",
        "(留空按“软件名称 Setup 版本号.exe”自动命名)",
        WS_CHILD,
        766,
        600,
        270,
        24,
        0,
        false,
    );
    state.tab_pages[0] = vec![
        l_an, e_an, l_av, e_av, l_pub, e_pub, l_web, e_web, l_dd, e_dd, l_dg, e_dg, l_ui, e_ui,
        l_od, e_od, b_out, l_on, e_on, l_on_hint,
    ];

    // --- Tab 1: Compression, DiskSpanning, Signing & Wizard Appearance ---
    let l_comp = ctrl(state, hwnd, "STATIC", "压缩算法：", WS_CHILD, 280, 152, 125, 22, 0, false);
    state.cmb_compression = ctrl(
        state,
        hwnd,
        "BUTTON",
        COMPRESSION_OPTIONS[0].1,
        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
        412,
        146,
        340,
        32,
        ID_CMB_COMPRESSION,
        false,
    );

    let l_priv = ctrl(state, hwnd, "STATIC", "运行权限：", WS_CHILD, 770, 152, 84, 22, 0, false);
    state.cmb_privileges = ctrl(
        state,
        hwnd,
        "BUTTON",
        "lowest (免UAC)",
        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
        858,
        146,
        176,
        32,
        ID_CMB_PRIVILEGES,
        false,
    );

    state.chk_spanning = ctrl(
        state,
        hwnd,
        "BUTTON",
        "开启多卷分片 (DiskSpanning=yes，支持 10GB+ 突破 4GB PE 限制)",
        WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        280,
        204,
        470,
        24,
        ID_CHK_SPANNING,
        false,
    );
    let (l_slice, e_slice) = add_framed_field(
        state,
        hwnd,
        1,
        "分片大小：",
        770,
        204,
        84,
        858,
        198,
        176,
        34,
        true,
    );
    state.edit_slice_size = e_slice;

    let (l_ico, e_ico) = add_framed_field(
        state,
        hwnd,
        1,
        "自定义图标 (.ico)：",
        280,
        262,
        125,
        412,
        256,
        514,
        34,
        false,
    );
    state.edit_setup_icon = e_ico;
    let b_ico = ctrl(
        state,
        hwnd,
        "BUTTON",
        "选择图标...",
        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
        938,
        256,
        96,
        34,
        ID_BTN_BROWSE_ICON,
        false,
    );

    let (l_sign, e_sign) = add_framed_field(
        state,
        hwnd,
        1,
        "签名命令 SignTool：",
        280,
        318,
        125,
        412,
        312,
        622,
        34,
        true,
    );
    state.edit_sign_tool = e_sign;

    // Wizard Theme card
    let l_wt = ctrl(state, hwnd, "STATIC", "向导默认主题：", WS_CHILD, 280, 464, 125, 22, 0, false);
    state.cmb_wiz_theme = ctrl(
        state,
        hwnd,
        "BUTTON",
        UiThemePreset::ALL[0].label_zh(),
        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
        412,
        458,
        320,
        32,
        ID_CMB_WIZ_THEME,
        false,
    );

    let l_wa = ctrl(state, hwnd, "STATIC", "向导默认强调色：", WS_CHILD, 280, 514, 125, 22, 0, false);
    state.cmb_wiz_accent = ctrl(
        state,
        hwnd,
        "BUTTON",
        UiAccentChoice::ALL[0].label_zh(),
        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
        412,
        508,
        320,
        32,
        ID_CMB_WIZ_ACCENT,
        false,
    );

    let l_wf = ctrl(state, hwnd, "STATIC", "向导默认字体：", WS_CHILD, 280, 564, 125, 22, 0, false);
    state.cmb_wiz_font = ctrl(
        state,
        hwnd,
        "BUTTON",
        UiFontPreset::ALL[0].label_zh(),
        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
        412,
        558,
        320,
        32,
        ID_CMB_WIZ_FONT,
        false,
    );

    let b_sync_wiz = ctrl(
        state,
        hwnd,
        "BUTTON",
        "一键同步当前 Studio 外观到安装包向导",
        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
        754,
        460,
        280,
        36,
        ID_BTN_SYNC_WIZ_THEME,
        false,
    );
    let l_wiz_tip = ctrl(
        state,
        hwnd,
        "STATIC",
        "提示：这些配置会自动写入 [Setup] SetupTheme / SetupAccent / SetupFont；\n终端用户在运行安装程序时也可通过右上角胶囊按钮随时切换喜欢的主题与字体。",
        WS_CHILD,
        280,
        608,
        750,
        40,
        0,
        false,
    );

    state.tab_pages[1] = vec![
        l_comp,
        state.cmb_compression,
        l_priv,
        state.cmb_privileges,
        state.chk_spanning,
        l_slice,
        e_slice,
        l_ico,
        e_ico,
        b_ico,
        l_sign,
        e_sign,
        l_wt,
        state.cmb_wiz_theme,
        l_wa,
        state.cmb_wiz_accent,
        l_wf,
        state.cmb_wiz_font,
        b_sync_wiz,
        l_wiz_tip,
    ];

    // --- Tab 2: Files ---
    state.lv_files = CreateWindowExW(
        0,
        WC_LISTVIEWW,
        null(),
        WS_CHILD | WS_TABSTOP | LVS_REPORT | LVS_SHOWSELALWAYS | LVS_SINGLESEL,
        274,
        142,
        768,
        444,
        hwnd,
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    SendMessageW(state.lv_files, WM_SETFONT, state.font_normal as usize, 1);
    SendMessageW(
        state.lv_files,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        0,
        LVS_EX_FULLROWSELECT as isize,
    );
    lv_insert_column(state.lv_files, 0, "源文件 / 文件夹", 410);
    lv_insert_column(state.lv_files, 1, "安装目标目录", 190);
    lv_insert_column(state.lv_files, 2, "重命名", 150);

    let b_af = ctrl(state, hwnd, "BUTTON", "添加文件", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, 274, 604, 114, 34, ID_BTN_ADD_FILE, false);
    let b_ad = ctrl(state, hwnd, "BUTTON", "添加文件夹", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, 400, 604, 118, 34, ID_BTN_ADD_DIR, false);
    let b_rf = ctrl(state, hwnd, "BUTTON", "删除选中", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, 530, 604, 114, 34, ID_BTN_REM_FILE, false);
    let b_cf = ctrl(state, hwnd, "BUTTON", "清空全部", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, 656, 604, 114, 34, ID_BTN_CLR_FILES, false);
    state.tab_pages[2] = vec![state.lv_files, b_af, b_ad, b_rf, b_cf];

    // --- Tab 3: License ---
    let b_ll = ctrl(state, hwnd, "BUTTON", "从文本文件加载协议...", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, 274, 144, 180, 32, ID_BTN_LOAD_LIC, false);
    let b_rl = ctrl(state, hwnd, "BUTTON", "恢复默认中文协议", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, 466, 144, 156, 32, ID_BTN_RESET_LIC, false);
    state.input_frames[3].push(InputBoxFrame {
        x: 274,
        y: 188,
        w: 768,
        h: 452,
    });
    state.edit_license = ctrl(
        state,
        hwnd,
        "EDIT",
        "",
        WS_CHILD | WS_VSCROLL | WS_TABSTOP | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32,
        286,
        198,
        744,
        432,
        0,
        true,
    );
    state.tab_pages[3] = vec![b_ll, b_rl, state.edit_license];

    // --- Tab 4: Icons ---
    state.lv_icons = CreateWindowExW(
        0,
        WC_LISTVIEWW,
        null(),
        WS_CHILD | WS_TABSTOP | LVS_REPORT | LVS_SHOWSELALWAYS | LVS_SINGLESEL,
        274,
        142,
        768,
        378,
        hwnd,
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    SendMessageW(state.lv_icons, WM_SETFONT, state.font_normal as usize, 1);
    SendMessageW(
        state.lv_icons,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        0,
        LVS_EX_FULLROWSELECT as isize,
    );
    lv_insert_column(state.lv_icons, 0, "快捷方式名称与位置", 300);
    lv_insert_column(state.lv_icons, 1, "目标程序", 290);
    lv_insert_column(state.lv_icons, 2, "参数", 160);

    let (l_in, e_in) = add_framed_field(state, hwnd, 4, "名称：", 274, 542, 54, 330, 536, 224, 34, false);
    state.edit_icon_name = e_in;
    let (l_it, e_it) = add_framed_field(state, hwnd, 4, "目标：", 566, 542, 54, 622, 536, 284, 34, false);
    state.edit_icon_target = e_it;
    let b_addi = ctrl(state, hwnd, "BUTTON", "添加快捷方式", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, 918, 536, 124, 34, ID_BTN_ADD_ICON, false);

    let b_autoi = ctrl(state, hwnd, "BUTTON", "一键生成开始菜单 + 桌面快捷方式", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, 274, 594, 250, 34, ID_BTN_AUTO_ICONS, false);
    let b_remi = ctrl(state, hwnd, "BUTTON", "删除选中", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, 536, 594, 114, 34, ID_BTN_REM_ICON, false);
    let b_clri = ctrl(state, hwnd, "BUTTON", "清空全部", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, 662, 594, 114, 34, ID_BTN_CLR_ICONS, false);
    state.tab_pages[4] = vec![
        state.lv_icons,
        l_in,
        e_in,
        l_it,
        e_it,
        b_addi,
        b_autoi,
        b_remi,
        b_clri,
    ];

    // --- Tab 5: ISS Script ---
    let l_iss = ctrl(
        state,
        hwnd,
        "STATIC",
        "以下展示实时同步生成的 Inno Setup (.iss) 脚本源码（切换分页或点击保存时双向解析回填）：",
        WS_CHILD,
        274,
        142,
        768,
        22,
        0,
        false,
    );
    state.input_frames[5].push(InputBoxFrame {
        x: 274,
        y: 170,
        w: 768,
        h: 470,
    });
    state.edit_iss_source = ctrl(
        state,
        hwnd,
        "EDIT",
        "",
        WS_CHILD | WS_VSCROLL | WS_HSCROLL | WS_TABSTOP | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_AUTOHSCROLL as u32,
        286,
        180,
        744,
        450,
        0,
        true,
    );
    state.tab_pages[5] = vec![l_iss, state.edit_iss_source];
}

unsafe fn switch_tab(hwnd: HWND, state: &mut StudioState, tab: usize) {
    let tab = tab.min(NAV_COUNT - 1);
    state.current_tab = tab;
    for (idx, ctrls) in state.tab_pages.iter().enumerate() {
        let cmd = if idx == tab { SW_SHOW } else { SW_HIDE };
        for &c in ctrls {
            ShowWindow(c, cmd);
        }
    }
    for &nb in &state.nav_buttons {
        InvalidateRect(nb, null(), 0);
    }
    InvalidateRect(hwnd, null(), 0);
}

unsafe fn on_tab_change(hwnd: HWND, state: &mut StudioState, new_tab: usize) {
    if state.current_tab == 5 && new_tab != 5 {
        if !sync_script_tab_to_model(hwnd, state) {
            return;
        }
        sync_model_to_ui(state);
    } else if state.current_tab != 5 && new_tab == 5 {
        sync_ui_to_model(state);
        set_text(state.edit_iss_source, &state.script.to_iss_string());
    }
    switch_tab(hwnd, state, new_tab);
}

unsafe fn sync_script_tab_to_model(hwnd: HWND, state: &mut StudioState) -> bool {
    let raw = get_text(state.edit_iss_source);
    if raw.trim().is_empty() {
        return true;
    }
    match IssParser::parse_str(&raw) {
        Ok(parsed) => {
            state.script = parsed;
            true
        }
        Err(err) => {
            msg_box(
                hwnd,
                "脚本解析错误",
                &format!("ISS 脚本语法错误：\n{:#}", err),
                MB_OK | MB_ICONERROR,
            );
            false
        }
    }
}

unsafe fn sync_ui_to_model(state: &mut StudioState) {
    state.script.setup.app_name = get_text(state.edit_app_name).trim().to_string();
    state.script.setup.app_version = get_text(state.edit_app_ver).trim().to_string();
    state.script.setup.app_publisher = get_text(state.edit_publisher).trim().to_string();
    state.script.setup.app_publisher_url = get_text(state.edit_website).trim().to_string();
    state.script.setup.default_dir_name = get_text(state.edit_default_dir).trim().to_string();
    state.script.setup.default_group_name = get_text(state.edit_default_group).trim().to_string();
    state.script.setup.uninstall_display_icon = get_text(state.edit_unins_icon).trim().to_string();
    state.script.setup.output_dir = get_text(state.edit_out_dir).trim().to_string();
    state.script.setup.output_base_filename = get_text(state.edit_out_name).trim().to_string();

    if let Some((val, _)) = COMPRESSION_OPTIONS.get(state.sel_compression) {
        state.script.setup.compression = (*val).to_string();
    }
    state.script.setup.privileges_required = if state.sel_privileges == 1 {
        "admin".to_string()
    } else {
        "lowest".to_string()
    };
    state.script.setup.disk_spanning =
        SendMessageW(state.chk_spanning, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;

    let slice_txt = get_text(state.edit_slice_size).trim().to_string();
    if let Some(bytes) = parse_size_ui(&slice_txt) {
        state.script.setup.disk_slice_size = bytes.max(64 * 1024);
    }

    state.script.setup.setup_icon_file = get_text(state.edit_setup_icon).trim().to_string();
    state.script.setup.sign_tool = get_text(state.edit_sign_tool).trim().to_string();

    if let Some(t) = UiThemePreset::ALL.get(state.sel_wiz_theme) {
        state.script.setup.setup_theme = t.key().to_string();
    }
    if let Some(a) = UiAccentChoice::ALL.get(state.sel_wiz_accent) {
        state.script.setup.setup_accent = a.key().to_string();
    }
    if let Some(f) = UiFontPreset::ALL.get(state.sel_wiz_font) {
        state.script.setup.setup_font = f.key().to_string();
    }

    state.script.setup.license_text = get_text(state.edit_license)
        .replace("\r\n", "\n")
        .trim_end()
        .to_string();
}

unsafe fn sync_model_to_ui(state: &mut StudioState) {
    set_text(state.edit_app_name, &state.script.setup.app_name);
    set_text(state.edit_app_ver, &state.script.setup.app_version);
    set_text(state.edit_publisher, &state.script.setup.app_publisher);
    set_text(state.edit_website, &state.script.setup.app_publisher_url);
    set_text(state.edit_default_dir, &state.script.setup.default_dir_name);
    set_text(state.edit_default_group, &state.script.setup.default_group_name);
    set_text(state.edit_unins_icon, &state.script.setup.uninstall_display_icon);
    set_text(state.edit_out_dir, &state.script.setup.output_dir);
    set_text(state.edit_out_name, &state.script.setup.output_base_filename);

    let comp_norm = state.script.setup.compression.trim().to_ascii_lowercase();
    state.sel_compression = COMPRESSION_OPTIONS
        .iter()
        .position(|(k, _)| *k == comp_norm)
        .unwrap_or_else(|| {
            if comp_norm.contains("store") || comp_norm.contains("none") {
                4
            } else if comp_norm.contains("brotli") || comp_norm.contains("lzma") {
                2
            } else {
                0
            }
        });
    set_text(state.cmb_compression, COMPRESSION_OPTIONS[state.sel_compression].1);

    state.sel_privileges =
        usize::from(state.script.setup.privileges_required.eq_ignore_ascii_case("admin"));
    set_text(
        state.cmb_privileges,
        if state.sel_privileges == 1 {
            "admin (管理员)"
        } else {
            "lowest (免UAC)"
        },
    );

    SendMessageW(
        state.chk_spanning,
        BM_SETCHECK,
        if state.script.setup.disk_spanning { 1 } else { 0 },
        0,
    );
    set_text(state.edit_slice_size, &format_size_ui(state.script.setup.disk_slice_size));
    set_text(state.edit_setup_icon, &state.script.setup.setup_icon_file);
    set_text(state.edit_sign_tool, &state.script.setup.sign_tool);

    state.sel_wiz_theme = UiThemePreset::from_key(&state.script.setup.setup_theme)
        .and_then(|t| UiThemePreset::ALL.iter().position(|&x| x == t))
        .unwrap_or(0);
    set_text(state.cmb_wiz_theme, UiThemePreset::ALL[state.sel_wiz_theme].label_zh());

    state.sel_wiz_accent = UiAccentChoice::from_key(&state.script.setup.setup_accent)
        .and_then(|a| UiAccentChoice::ALL.iter().position(|&x| x == a))
        .unwrap_or(0);
    set_text(state.cmb_wiz_accent, UiAccentChoice::ALL[state.sel_wiz_accent].label_zh());

    state.sel_wiz_font = UiFontPreset::from_key(&state.script.setup.setup_font)
        .and_then(|f| UiFontPreset::ALL.iter().position(|&x| x == f))
        .unwrap_or(0);
    set_text(state.cmb_wiz_font, UiFontPreset::ALL[state.sel_wiz_font].label_zh());

    let lic_crlf = state
        .script
        .setup
        .license_text
        .replace("\r\n", "\n")
        .replace('\n', "\r\n");
    set_text(state.edit_license, &lic_crlf);

    refresh_files_listview(state);
    refresh_icons_listview(state);
    set_text(state.edit_iss_source, &state.script.to_iss_string());
}

unsafe fn refresh_files_listview(state: &StudioState) {
    lv_clear(state.lv_files);
    for (idx, f) in state.script.files.iter().enumerate() {
        lv_add_row(state.lv_files, idx as i32, &[&f.source, &f.dest_dir, &f.dest_name]);
    }
}

unsafe fn refresh_icons_listview(state: &StudioState) {
    lv_clear(state.lv_icons);
    for (idx, ic) in state.script.icons.iter().enumerate() {
        lv_add_row(state.lv_icons, idx as i32, &[&ic.name, &ic.filename, &ic.parameters]);
    }
}

unsafe fn handle_command(hwnd: HWND, state: &mut StudioState, id: usize) {
    if (ID_NAV_BASE..ID_NAV_BASE + NAV_COUNT).contains(&id) {
        on_tab_change(hwnd, state, id - ID_NAV_BASE);
        return;
    }

    match id {
        ID_CMB_THEME => {
            let labels: Vec<&str> = UiThemePreset::ALL.iter().map(|t| t.label_zh()).collect();
            let cur = UiThemePreset::ALL
                .iter()
                .position(|&t| t == state.appearance.theme)
                .unwrap_or(0);
            if let Some(i) = show_popup_selector(hwnd, state.cmb_theme, &labels, cur) {
                state.appearance.theme = UiThemePreset::ALL[i];
                set_text(state.cmb_theme, state.appearance.theme.short_label_zh());
                state.rebuild_theme_resources(hwnd);
            }
        }
        ID_CMB_ACCENT => {
            let labels: Vec<&str> = UiAccentChoice::ALL.iter().map(|a| a.label_zh()).collect();
            let cur = UiAccentChoice::ALL
                .iter()
                .position(|&a| a == state.appearance.accent)
                .unwrap_or(0);
            if let Some(i) = show_popup_selector(hwnd, state.cmb_accent, &labels, cur) {
                state.appearance.accent = UiAccentChoice::ALL[i];
                set_text(state.cmb_accent, state.appearance.accent.label_zh());
                state.rebuild_theme_resources(hwnd);
            }
        }
        ID_CMB_FONT => {
            let labels: Vec<&str> = UiFontPreset::ALL.iter().map(|f| f.label_zh()).collect();
            let cur = UiFontPreset::ALL
                .iter()
                .position(|&f| f == state.appearance.font)
                .unwrap_or(0);
            if let Some(i) = show_popup_selector(hwnd, state.cmb_font, &labels, cur) {
                state.appearance.font = UiFontPreset::ALL[i];
                set_text(state.cmb_font, state.appearance.font.label_zh());
                state.rebuild_theme_resources(hwnd);
            }
        }
        ID_CMB_COMPRESSION => {
            let labels: Vec<&str> = COMPRESSION_OPTIONS.iter().map(|c| c.1).collect();
            if let Some(i) =
                show_popup_selector(hwnd, state.cmb_compression, &labels, state.sel_compression)
            {
                state.sel_compression = i;
                set_text(state.cmb_compression, COMPRESSION_OPTIONS[i].1);
            }
        }
        ID_CMB_PRIVILEGES => {
            let labels = ["lowest (免UAC)", "admin (管理员)"];
            if let Some(i) =
                show_popup_selector(hwnd, state.cmb_privileges, &labels, state.sel_privileges)
            {
                state.sel_privileges = i;
                set_text(state.cmb_privileges, labels[i]);
            }
        }
        ID_CMB_WIZ_THEME => {
            let labels: Vec<&str> = UiThemePreset::ALL.iter().map(|t| t.label_zh()).collect();
            if let Some(i) =
                show_popup_selector(hwnd, state.cmb_wiz_theme, &labels, state.sel_wiz_theme)
            {
                state.sel_wiz_theme = i;
                set_text(state.cmb_wiz_theme, UiThemePreset::ALL[i].label_zh());
            }
        }
        ID_CMB_WIZ_ACCENT => {
            let labels: Vec<&str> = UiAccentChoice::ALL.iter().map(|a| a.label_zh()).collect();
            if let Some(i) =
                show_popup_selector(hwnd, state.cmb_wiz_accent, &labels, state.sel_wiz_accent)
            {
                state.sel_wiz_accent = i;
                set_text(state.cmb_wiz_accent, UiAccentChoice::ALL[i].label_zh());
            }
        }
        ID_CMB_WIZ_FONT => {
            let labels: Vec<&str> = UiFontPreset::ALL.iter().map(|f| f.label_zh()).collect();
            if let Some(i) =
                show_popup_selector(hwnd, state.cmb_wiz_font, &labels, state.sel_wiz_font)
            {
                state.sel_wiz_font = i;
                set_text(state.cmb_wiz_font, UiFontPreset::ALL[i].label_zh());
            }
        }
        ID_BTN_SCALE_0..=ID_BTN_SCALE_2 => {
            state.appearance.scale = UiFontScale::ALL[id - ID_BTN_SCALE_0];
            state.rebuild_theme_resources(hwnd);
        }
        ID_BTN_SYNC_WIZ_THEME => {
            state.sel_wiz_theme = UiThemePreset::ALL
                .iter()
                .position(|&t| t == state.appearance.theme)
                .unwrap_or(0);
            state.sel_wiz_accent = UiAccentChoice::ALL
                .iter()
                .position(|&a| a == state.appearance.accent)
                .unwrap_or(0);
            state.sel_wiz_font = UiFontPreset::ALL
                .iter()
                .position(|&f| f == state.appearance.font)
                .unwrap_or(0);
            set_text(state.cmb_wiz_theme, UiThemePreset::ALL[state.sel_wiz_theme].label_zh());
            set_text(state.cmb_wiz_accent, UiAccentChoice::ALL[state.sel_wiz_accent].label_zh());
            set_text(state.cmb_wiz_font, UiFontPreset::ALL[state.sel_wiz_font].label_zh());
            sync_ui_to_model(state);
            set_text(state.lbl_status, "已将当前 Studio 主题与字体同步至生成向导默认配置");
        }
        ID_BTN_BROWSE_ICON => {
            if let Some(path) = open_file_dialog(
                hwnd,
                "选择自定义安装包图标 (.ico)",
                &[("图标文件", "*.ico"), ("所有文件", "*.*")],
            ) {
                set_text(state.edit_setup_icon, &path);
            }
        }
        ID_BTN_QUICK_BUILD => start_build(hwnd, state),
        ID_BTN_SMART_IMPORT => smart_import_folder(hwnd, state),
        ID_BTN_OPEN_SCRIPT => open_script(hwnd, state),
        ID_BTN_SAVE_SCRIPT => save_script(hwnd, state),
        ID_BTN_TEMPLATE => {
            state.script = default_studio_script();
            state.current_script_path = None;
            sync_model_to_ui(state);
            set_text(state.lbl_status, "已恢复默认模板");
        }
        ID_BTN_BROWSE_OUT => {
            if let Some(dir) = pick_folder(hwnd, "选择安装包输出目录") {
                set_text(state.edit_out_dir, &dir);
            }
        }
        ID_BTN_ADD_FILE => {
            if let Some(path) = open_file_dialog(hwnd, "选择要打包的文件", &[("所有文件", "*.*")]) {
                state.script.files.push(FileEntry {
                    source: path,
                    dest_dir: "{app}".to_string(),
                    ..Default::default()
                });
                refresh_files_listview(state);
            }
        }
        ID_BTN_ADD_DIR => {
            if let Some(dir) = pick_folder(hwnd, "选择要打包的文件夹") {
                state.script.files.push(FileEntry {
                    source: dir,
                    dest_dir: "{app}".to_string(),
                    ..Default::default()
                });
                refresh_files_listview(state);
            }
        }
        ID_BTN_REM_FILE => {
            if let Some(idx) = lv_get_selected_index(state.lv_files) {
                if idx < state.script.files.len() {
                    state.script.files.remove(idx);
                    lv_delete_row(state.lv_files, idx);
                }
            }
        }
        ID_BTN_CLR_FILES => {
            if msg_box(hwnd, "确认", "确定清空所有文件吗？", MB_YESNO | MB_ICONQUESTION) == IDYES {
                state.script.files.clear();
                lv_clear(state.lv_files);
            }
        }
        ID_BTN_LOAD_LIC => {
            if let Some(path) = open_file_dialog(
                hwnd,
                "选择许可协议文本文件",
                &[("文本文件", "*.txt"), ("所有文件", "*.*")],
            ) {
                if let Ok(content) = fs::read_to_string(&path) {
                    state.script.setup.license_text = content.clone();
                    set_text(
                        state.edit_license,
                        &content.replace("\r\n", "\n").replace('\n', "\r\n"),
                    );
                }
            }
        }
        ID_BTN_RESET_LIC => {
            let def = default_license_text();
            state.script.setup.license_text = def.clone();
            set_text(state.edit_license, &def.replace('\n', "\r\n"));
        }
        ID_BTN_ADD_ICON => {
            let name = get_text(state.edit_icon_name).trim().to_string();
            let target = get_text(state.edit_icon_target).trim().to_string();
            if !name.is_empty() && !target.is_empty() {
                state.script.icons.push(IconEntry {
                    name,
                    filename: target,
                    ..Default::default()
                });
                refresh_icons_listview(state);
            }
        }
        ID_BTN_AUTO_ICONS => {
            sync_ui_to_model(state);
            let app_name = state.script.setup.app_name.clone();
            let exe_target = detect_main_exe_target(&state.script.files)
                .unwrap_or_else(|| r"{app}\MyProg.exe".to_string());
            state.script.icons.push(IconEntry {
                name: format!(r"{{group}}\{}", app_name),
                filename: exe_target.clone(),
                ..Default::default()
            });
            state.script.icons.push(IconEntry {
                name: format!(r"{{autodesktop}}\{}", app_name),
                filename: exe_target,
                ..Default::default()
            });
            refresh_icons_listview(state);
        }
        ID_BTN_REM_ICON => {
            if let Some(idx) = lv_get_selected_index(state.lv_icons) {
                if idx < state.script.icons.len() {
                    state.script.icons.remove(idx);
                    lv_delete_row(state.lv_icons, idx);
                }
            }
        }
        ID_BTN_CLR_ICONS => {
            state.script.icons.clear();
            lv_clear(state.lv_icons);
        }
        _ => {}
    }
}

unsafe fn smart_import_folder(hwnd: HWND, state: &mut StudioState) {
    let Some(folder) = pick_folder(hwnd, "选择您的软件文件夹") else {
        return;
    };
    sync_ui_to_model(state);

    let folder_path = PathBuf::from(&folder);
    let folder_name = folder_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("我的程序")
        .to_string();

    state.script.files.clear();
    state.script.files.push(FileEntry {
        source: folder.clone(),
        dest_dir: "{app}".to_string(),
        ..Default::default()
    });

    if state.script.setup.app_name.trim().is_empty() || state.script.setup.app_name == "我的程序" {
        state.script.setup.app_name = folder_name.clone();
        state.script.setup.default_group_name = folder_name.clone();
        state.script.setup.default_dir_name = format!(r"{{autopf}}\{}", folder_name);
    }

    let mut main_exe: Option<String> = None;
    if let Ok(entries) = fs::read_dir(&folder_path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                    let lower = name.to_ascii_lowercase();
                    if lower.ends_with(".exe") && !lower.starts_with("unins") {
                        main_exe = Some(name.to_string());
                        break;
                    }
                }
            }
        }
    }

    if let Some(ref exe_name) = main_exe {
        let app_name = state.script.setup.app_name.clone();
        let target = format!(r"{{app}}\{}", exe_name);
        state.script.setup.uninstall_display_icon = target.clone();
        state.script.icons.clear();
        state.script.icons.push(IconEntry {
            name: format!(r"{{group}}\{}", app_name),
            filename: target.clone(),
            ..Default::default()
        });
        state.script.icons.push(IconEntry {
            name: format!(r"{{autodesktop}}\{}", app_name),
            filename: target,
            ..Default::default()
        });
    }

    sync_model_to_ui(state);
    set_text(
        state.lbl_status,
        &format!(
            "已导入软件文件夹：{}（主程序：{}）",
            folder,
            main_exe.as_deref().unwrap_or("未检测到")
        ),
    );
}

unsafe fn open_script(hwnd: HWND, state: &mut StudioState) {
    let Some(path) = open_file_dialog(
        hwnd,
        "打开安装脚本",
        &[("Inno 安装脚本", "*.iss"), ("所有文件", "*.*")],
    ) else {
        return;
    };
    let pb = PathBuf::from(&path);
    match IssParser::parse_file(&pb) {
        Ok(parsed) => {
            state.script = parsed;
            state.current_script_path = Some(pb);
            sync_model_to_ui(state);
            set_text(state.lbl_status, &format!("已加载脚本：{}", path));
        }
        Err(err) => {
            msg_box(
                hwnd,
                "打开失败",
                &format!("无法加载脚本：\n{:#}", err),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

unsafe fn save_script(hwnd: HWND, state: &mut StudioState) {
    if state.current_tab == 5 {
        if !sync_script_tab_to_model(hwnd, state) {
            return;
        }
        sync_model_to_ui(state);
    } else {
        sync_ui_to_model(state);
    }

    let target_path = if let Some(ref p) = state.current_script_path {
        p.clone()
    } else if let Some(chosen) = save_file_dialog(
        hwnd,
        "保存安装脚本",
        "iss",
        &[("Inno 安装脚本", "*.iss"), ("所有文件", "*.*")],
    ) {
        PathBuf::from(chosen)
    } else {
        return;
    };

    let iss_text = state.script.to_iss_string();
    if let Err(err) = fs::write(&target_path, &iss_text) {
        msg_box(
            hwnd,
            "保存失败",
            &format!("写入脚本失败：\n{}", err),
            MB_OK | MB_ICONERROR,
        );
        return;
    }

    state.current_script_path = Some(target_path.clone());
    set_text(state.edit_iss_source, &iss_text);
    set_text(
        state.lbl_status,
        &format!("已保存脚本：{}", target_path.display()),
    );
}

unsafe fn start_build(hwnd: HWND, state: &mut StudioState) {
    if state.is_building {
        return;
    }

    if state.current_tab == 5 {
        if !sync_script_tab_to_model(hwnd, state) {
            return;
        }
        sync_model_to_ui(state);
    } else {
        sync_ui_to_model(state);
    }

    if state.script.setup.app_name.trim().is_empty() {
        msg_box(hwnd, "提示", "请先填写软件名称！", MB_OK | MB_ICONERROR);
        return;
    }
    if state.script.files.is_empty() {
        if msg_box(
            hwnd,
            "未添加文件",
            "尚未添加任何文件，是否现在选择一个软件文件夹？",
            MB_YESNO | MB_ICONQUESTION,
        ) == IDYES
        {
            smart_import_folder(hwnd, state);
        }
        return;
    }

    state.is_building = true;
    EnableWindow(state.btn_build, 0);
    set_text(state.lbl_status, "正在流式压缩并构建安装包...");

    let script = state.script.clone();
    let base_dir = state
        .current_script_path
        .as_ref()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let hwnd_val = hwnd as isize;

    thread::spawn(move || {
        let target_hwnd = hwnd_val as HWND;
        match InstallerBuilder::build(&script, &base_dir, None, None) {
            Ok(report) => {
                PostMessageW(
                    target_hwnd,
                    WM_APP_BUILD_OK,
                    0,
                    Box::into_raw(Box::new(report)) as isize,
                );
            }
            Err(err) => {
                PostMessageW(
                    target_hwnd,
                    WM_APP_BUILD_ERR,
                    0,
                    Box::into_raw(Box::new(format!("{:#}", err))) as isize,
                );
            }
        }
    });
}

fn parse_size_ui(raw: &str) -> Option<u64> {
    let s = raw.trim().to_ascii_uppercase();
    if let Some(num) = s.strip_suffix("GB").or_else(|| s.strip_suffix('G')) {
        return num
            .trim()
            .parse::<u64>()
            .ok()
            .map(|v| v.saturating_mul(1024 * 1024 * 1024));
    }
    if let Some(num) = s.strip_suffix("MB").or_else(|| s.strip_suffix('M')) {
        return num
            .trim()
            .parse::<u64>()
            .ok()
            .map(|v| v.saturating_mul(1024 * 1024));
    }
    if let Some(num) = s.strip_suffix("KB").or_else(|| s.strip_suffix('K')) {
        return num.trim().parse::<u64>().ok().map(|v| v.saturating_mul(1024));
    }
    s.parse::<u64>().ok()
}

fn format_size_ui(bytes: u64) -> String {
    if bytes.is_multiple_of(1024 * 1024) {
        format!("{}M", bytes / (1024 * 1024))
    } else if bytes == 1_500_000_000 {
        "1500M".to_string()
    } else {
        bytes.to_string()
    }
}

fn detect_main_exe_target(files: &[FileEntry]) -> Option<String> {
    for f in files {
        let p = Path::new(&f.source);
        if p.is_file() {
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                if name.to_ascii_lowercase().ends_with(".exe") {
                    return Some(format!(r"{{app}}\{}", name));
                }
            }
        } else if p.is_dir() {
            if let Ok(entries) = fs::read_dir(p) {
                for e in entries.flatten() {
                    let ep = e.path();
                    if ep.is_file() {
                        if let Some(name) = ep.file_name().and_then(|s| s.to_str()) {
                            let lower = name.to_ascii_lowercase();
                            if lower.ends_with(".exe") && !lower.starts_with("unins") {
                                return Some(format!(r"{{app}}\{}", name));
                            }
                        }
                    }
                }
            }
        }
    }
    None
}
