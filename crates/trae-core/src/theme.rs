use serde::{Deserialize, Serialize};

/// 8 套经过精校的设计师级全局视觉主题（对齐现代桌面工作台对比度与层次规范）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiThemePreset {
    #[default]
    LinearCharcoal,
    AppleLight,
    CatppuccinMocha,
    TokyoNight,
    VercelNoir,
    GitHubDimmed,
    NordFrost,
    WarmIvory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Win32 GDI COLORREF (`0x00BBGGRR`)
    pub const fn colorref(self) -> u32 {
        ((self.2 as u32) << 16) | ((self.1 as u32) << 8) | (self.0 as u32)
    }

    /// GDI+ ARGB (`0xAARRGGBB`)
    pub const fn argb(self, alpha: u8) -> u32 {
        ((alpha as u32) << 24) | ((self.0 as u32) << 16) | ((self.1 as u32) << 8) | (self.2 as u32)
    }

    pub const fn blend(self, other: Self, t_num: u32, t_den: u32) -> Self {
        let inv = t_den.saturating_sub(t_num);
        let r = ((self.0 as u32 * inv + other.0 as u32 * t_num) / t_den) as u8;
        let g = ((self.1 as u32 * inv + other.1 as u32 * t_num) / t_den) as u8;
        let b = ((self.2 as u32 * inv + other.2 as u32 * t_num) / t_den) as u8;
        Self(r, g, b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub canvas_bg: Rgb,
    pub sidebar_bg: Rgb,
    pub header_bg: Rgb,
    pub card_bg: Rgb,
    pub control_bg: Rgb,
    pub control_hover: Rgb,
    pub input_bg: Rgb,
    pub border: Rgb,
    pub border_strong: Rgb,
    pub text_primary: Rgb,
    pub text_secondary: Rgb,
    pub text_muted: Rgb,
    pub accent: Rgb,
    pub accent_hover: Rgb,
    pub ok: Rgb,
    pub warn: Rgb,
    pub danger: Rgb,
}

impl UiThemePreset {
    pub const ALL: [Self; 8] = [
        Self::LinearCharcoal,
        Self::AppleLight,
        Self::CatppuccinMocha,
        Self::TokyoNight,
        Self::VercelNoir,
        Self::GitHubDimmed,
        Self::NordFrost,
        Self::WarmIvory,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::LinearCharcoal => "linear-charcoal",
            Self::AppleLight => "apple-light",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::TokyoNight => "tokyo-night",
            Self::VercelNoir => "vercel-noir",
            Self::GitHubDimmed => "github-dimmed",
            Self::NordFrost => "nord-frost",
            Self::WarmIvory => "warm-ivory",
        }
    }

    pub fn from_key(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        Self::ALL.into_iter().find(|p| p.key() == norm)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::LinearCharcoal => "Linear 极简深炭 (Dark)",
            Self::AppleLight => "Apple 极简浅白 (Light)",
            Self::CatppuccinMocha => "Catppuccin 摩卡 (Dark)",
            Self::TokyoNight => "Tokyo Night 夜蓝 (Dark)",
            Self::VercelNoir => "Vercel 极客纯黑 (Dark)",
            Self::GitHubDimmed => "GitHub 柔暗石板 (Dark)",
            Self::NordFrost => "Nord 极光北欧 (Dark)",
            Self::WarmIvory => "暖玉象牙护眼 (Light)",
        }
    }

    pub const fn short_label_zh(self) -> &'static str {
        match self {
            Self::LinearCharcoal => "Linear 深炭",
            Self::AppleLight => "Apple 浅白",
            Self::CatppuccinMocha => "摩卡 Mocha",
            Self::TokyoNight => "Tokyo Night",
            Self::VercelNoir => "Vercel 纯黑",
            Self::GitHubDimmed => "GitHub 暗灰",
            Self::NordFrost => "Nord 北欧",
            Self::WarmIvory => "暖玉象牙",
        }
    }

    pub const fn palette(self) -> ThemePalette {
        match self {
            Self::LinearCharcoal => ThemePalette {
                is_dark: true,
                canvas_bg: Rgb(17, 18, 21),
                sidebar_bg: Rgb(20, 22, 27),
                header_bg: Rgb(21, 23, 29),
                card_bg: Rgb(26, 28, 34),
                control_bg: Rgb(35, 38, 47),
                control_hover: Rgb(47, 51, 63),
                input_bg: Rgb(13, 14, 18),
                border: Rgb(46, 50, 62),
                border_strong: Rgb(76, 84, 106),
                text_primary: Rgb(238, 240, 244),
                text_secondary: Rgb(186, 193, 208),
                text_muted: Rgb(136, 143, 160),
                accent: Rgb(94, 106, 210),
                accent_hover: Rgb(118, 129, 230),
                ok: Rgb(52, 211, 153),
                warn: Rgb(251, 191, 36),
                danger: Rgb(248, 113, 113),
            },
            Self::AppleLight => ThemePalette {
                is_dark: false,
                canvas_bg: Rgb(245, 245, 247),
                sidebar_bg: Rgb(236, 238, 243),
                header_bg: Rgb(255, 255, 255),
                card_bg: Rgb(255, 255, 255),
                control_bg: Rgb(234, 237, 243),
                control_hover: Rgb(222, 226, 235),
                input_bg: Rgb(252, 253, 255),
                border: Rgb(214, 218, 227),
                border_strong: Rgb(168, 176, 192),
                text_primary: Rgb(24, 24, 27),
                text_secondary: Rgb(68, 72, 82),
                text_muted: Rgb(113, 118, 130),
                accent: Rgb(0, 113, 227),
                accent_hover: Rgb(20, 130, 242),
                ok: Rgb(5, 150, 105),
                warn: Rgb(217, 119, 6),
                danger: Rgb(220, 38, 38),
            },
            Self::CatppuccinMocha => ThemePalette {
                is_dark: true,
                canvas_bg: Rgb(24, 24, 37),
                sidebar_bg: Rgb(20, 20, 32),
                header_bg: Rgb(27, 27, 42),
                card_bg: Rgb(31, 31, 48),
                control_bg: Rgb(45, 47, 68),
                control_hover: Rgb(60, 63, 90),
                input_bg: Rgb(17, 17, 27),
                border: Rgb(66, 69, 94),
                border_strong: Rgb(116, 127, 166),
                text_primary: Rgb(205, 214, 244),
                text_secondary: Rgb(172, 180, 212),
                text_muted: Rgb(140, 147, 175),
                accent: Rgb(114, 135, 253),
                accent_hover: Rgb(137, 156, 255),
                ok: Rgb(166, 227, 161),
                warn: Rgb(249, 226, 175),
                danger: Rgb(243, 139, 168),
            },
            Self::TokyoNight => ThemePalette {
                is_dark: true,
                canvas_bg: Rgb(22, 24, 35),
                sidebar_bg: Rgb(18, 20, 30),
                header_bg: Rgb(25, 28, 42),
                card_bg: Rgb(30, 34, 51),
                control_bg: Rgb(41, 46, 68),
                control_hover: Rgb(55, 62, 92),
                input_bg: Rgb(16, 18, 27),
                border: Rgb(56, 64, 94),
                border_strong: Rgb(96, 114, 168),
                text_primary: Rgb(206, 215, 245),
                text_secondary: Rgb(166, 177, 216),
                text_muted: Rgb(126, 136, 176),
                accent: Rgb(97, 140, 238),
                accent_hover: Rgb(122, 162, 247),
                ok: Rgb(115, 218, 202),
                warn: Rgb(224, 175, 104),
                danger: Rgb(247, 118, 142),
            },
            Self::VercelNoir => ThemePalette {
                is_dark: true,
                canvas_bg: Rgb(10, 10, 11),
                sidebar_bg: Rgb(14, 14, 16),
                header_bg: Rgb(14, 14, 16),
                card_bg: Rgb(20, 20, 23),
                control_bg: Rgb(30, 30, 34),
                control_hover: Rgb(44, 44, 50),
                input_bg: Rgb(6, 6, 7),
                border: Rgb(44, 44, 49),
                border_strong: Rgb(80, 80, 89),
                text_primary: Rgb(242, 242, 242),
                text_secondary: Rgb(190, 190, 196),
                text_muted: Rgb(138, 138, 145),
                accent: Rgb(16, 163, 127),
                accent_hover: Rgb(28, 186, 147),
                ok: Rgb(16, 185, 129),
                warn: Rgb(245, 158, 11),
                danger: Rgb(239, 68, 68),
            },
            Self::GitHubDimmed => ThemePalette {
                is_dark: true,
                canvas_bg: Rgb(28, 33, 40),
                sidebar_bg: Rgb(23, 28, 34),
                header_bg: Rgb(31, 36, 44),
                card_bg: Rgb(35, 41, 49),
                control_bg: Rgb(46, 53, 62),
                control_hover: Rgb(60, 68, 79),
                input_bg: Rgb(21, 26, 32),
                border: Rgb(64, 72, 83),
                border_strong: Rgb(99, 110, 123),
                text_primary: Rgb(212, 222, 232),
                text_secondary: Rgb(173, 186, 199),
                text_muted: Rgb(128, 140, 154),
                accent: Rgb(65, 132, 228),
                accent_hover: Rgb(88, 152, 242),
                ok: Rgb(87, 171, 90),
                warn: Rgb(210, 153, 34),
                danger: Rgb(229, 83, 75),
            },
            Self::NordFrost => ThemePalette {
                is_dark: true,
                canvas_bg: Rgb(46, 52, 64),
                sidebar_bg: Rgb(39, 44, 54),
                header_bg: Rgb(42, 48, 59),
                card_bg: Rgb(56, 63, 78),
                control_bg: Rgb(67, 76, 94),
                control_hover: Rgb(79, 90, 110),
                input_bg: Rgb(36, 41, 51),
                border: Rgb(76, 86, 106),
                border_strong: Rgb(106, 120, 146),
                text_primary: Rgb(236, 239, 244),
                text_secondary: Rgb(216, 222, 233),
                text_muted: Rgb(154, 165, 184),
                accent: Rgb(94, 129, 172),
                accent_hover: Rgb(129, 161, 193),
                ok: Rgb(163, 190, 140),
                warn: Rgb(235, 203, 139),
                danger: Rgb(191, 97, 106),
            },
            Self::WarmIvory => ThemePalette {
                is_dark: false,
                canvas_bg: Rgb(250, 247, 242),
                sidebar_bg: Rgb(242, 236, 225),
                header_bg: Rgb(255, 254, 251),
                card_bg: Rgb(255, 254, 251),
                control_bg: Rgb(238, 231, 219),
                control_hover: Rgb(226, 217, 202),
                input_bg: Rgb(255, 254, 251),
                border: Rgb(222, 213, 198),
                border_strong: Rgb(186, 173, 154),
                text_primary: Rgb(34, 29, 24),
                text_secondary: Rgb(84, 76, 66),
                text_muted: Rgb(122, 112, 99),
                accent: Rgb(31, 111, 120),
                accent_hover: Rgb(23, 89, 96),
                ok: Rgb(46, 125, 91),
                warn: Rgb(180, 83, 9),
                danger: Rgb(185, 28, 28),
            },
        }
    }
}

/// 7 种可叠加在任意主题之上的品牌强调色
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiAccentChoice {
    #[default]
    ThemeDefault,
    Indigo,
    OceanBlue,
    Emerald,
    Rose,
    Amber,
    Violet,
}

impl UiAccentChoice {
    pub const ALL: [Self; 7] = [
        Self::ThemeDefault,
        Self::Indigo,
        Self::OceanBlue,
        Self::Emerald,
        Self::Rose,
        Self::Amber,
        Self::Violet,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::ThemeDefault => "default",
            Self::Indigo => "indigo",
            Self::OceanBlue => "ocean",
            Self::Emerald => "emerald",
            Self::Rose => "rose",
            Self::Amber => "amber",
            Self::Violet => "violet",
        }
    }

    pub fn from_key(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        Self::ALL.into_iter().find(|c| c.key() == norm)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ThemeDefault => "跟随主题",
            Self::Indigo => "靛蓝 Indigo",
            Self::OceanBlue => "深海 Ocean",
            Self::Emerald => "祖母绿 Emerald",
            Self::Rose => "绯红 Rose",
            Self::Amber => "琥珀 Amber",
            Self::Violet => "紫罗兰 Violet",
        }
    }

    pub const fn resolve(self, base: ThemePalette) -> (Rgb, Rgb) {
        match self {
            Self::ThemeDefault => (base.accent, base.accent_hover),
            Self::Indigo => (Rgb(94, 106, 210), Rgb(118, 129, 230)),
            Self::OceanBlue => (Rgb(14, 116, 224), Rgb(37, 136, 240)),
            Self::Emerald => (Rgb(16, 163, 127), Rgb(26, 184, 144)),
            Self::Rose => (Rgb(225, 29, 72), Rgb(244, 63, 94)),
            Self::Amber => (Rgb(217, 119, 6), Rgb(238, 138, 22)),
            Self::Violet => (Rgb(139, 92, 246), Rgb(158, 118, 252)),
        }
    }
}

/// 7 套系统级 ClearType 字体排版预设（零网络依赖、支持多级候选回退）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiFontPreset {
    #[default]
    ModernYaHei,
    FluentSegoe,
    ScientificArial,
    DengXianGeometric,
    HumanistKai,
    EditorialSerif,
    GeekMono,
}

impl UiFontPreset {
    pub const ALL: [Self; 7] = [
        Self::ModernYaHei,
        Self::FluentSegoe,
        Self::ScientificArial,
        Self::DengXianGeometric,
        Self::HumanistKai,
        Self::EditorialSerif,
        Self::GeekMono,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::ModernYaHei => "modern-yahei",
            Self::FluentSegoe => "fluent-segoe",
            Self::ScientificArial => "scientific-arial",
            Self::DengXianGeometric => "dengxian",
            Self::HumanistKai => "humanist-kai",
            Self::EditorialSerif => "editorial-serif",
            Self::GeekMono => "geek-mono",
        }
    }

    pub fn from_key(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        Self::ALL.into_iter().find(|f| f.key() == norm)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ModernYaHei => "现代雅黑 (YaHei UI)",
            Self::FluentSegoe => "Fluent 微软 (Segoe UI)",
            Self::ScientificArial => "科研刊物 (Arial + 雅黑)",
            Self::DengXianGeometric => "纤细几何 (等线体)",
            Self::HumanistKai => "人文楷韵 (楷体 KaiTi)",
            Self::EditorialSerif => "书卷衬线 (宋体 SimSun)",
            Self::GeekMono => "极客等宽 (Cascadia)",
        }
    }

    /// Windows GDI CreateFontW primary face & fallback candidates
    pub const fn ui_face_candidates(self) -> &'static [&'static str] {
        match self {
            Self::ModernYaHei => &["Microsoft YaHei UI", "Noto Sans SC", "Segoe UI"],
            Self::FluentSegoe => &["Segoe UI Variable Text", "Segoe UI", "Microsoft YaHei UI"],
            Self::ScientificArial => &["Arial", "Microsoft YaHei UI"],
            Self::DengXianGeometric => &["DengXian", "Microsoft YaHei UI"],
            Self::HumanistKai => &["LXGW WenKai", "KaiTi", "Microsoft YaHei UI"],
            Self::EditorialSerif => &["Noto Serif SC", "SimSun", "Microsoft YaHei UI"],
            Self::GeekMono => &["Cascadia Mono", "Consolas", "Microsoft YaHei UI"],
        }
    }

    pub const fn mono_face_candidates(self) -> &'static [&'static str] {
        match self {
            Self::ModernYaHei
            | Self::FluentSegoe
            | Self::ScientificArial
            | Self::DengXianGeometric
            | Self::GeekMono => &["Cascadia Mono", "Cascadia Code", "Consolas"],
            Self::HumanistKai | Self::EditorialSerif => &["Consolas", "Cascadia Mono"],
        }
    }
}

/// 3 档字号密度
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiFontScale {
    Compact,
    #[default]
    Standard,
    Comfortable,
}

impl UiFontScale {
    pub const ALL: [Self; 3] = [Self::Compact, Self::Standard, Self::Comfortable];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Compact => "紧凑 (9pt)",
            Self::Standard => "标准 (10pt)",
            Self::Comfortable => "舒适 (11pt)",
        }
    }

    pub const fn body_pt(self) -> i32 {
        match self {
            Self::Compact => 9,
            Self::Standard => 10,
            Self::Comfortable => 11,
        }
    }
}

/// 统一的外观配置快照（Studio 持久化 & Stub 向导共用）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    pub theme: UiThemePreset,
    pub accent: UiAccentChoice,
    pub font: UiFontPreset,
    pub scale: UiFontScale,
}

impl AppearanceConfig {
    pub fn resolved_palette(self) -> ThemePalette {
        let mut pal = self.theme.palette();
        let (acc, acc_hover) = self.accent.resolve(pal);
        pal.accent = acc;
        pal.accent_hover = acc_hover;
        pal
    }
}
