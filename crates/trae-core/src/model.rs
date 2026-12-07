use serde::{Deserialize, Serialize};

pub const DEFAULT_DISK_SLICE_SIZE: u64 = 1_500_000_000; // 1.5 GB (safely below Windows 2GB/4GB PE limit)
pub const AUTO_SPAN_PE_LIMIT: u64 = 1_610_612_736; // 1.5 GiB automatic safety threshold for single-file EXE

pub fn default_license_text() -> String {
    concat!(
        "最终用户许可协议\n",
        "==========================\n\n",
        "重要 - 请仔细阅读：\n\n",
        "本最终用户许可协议（以下简称\"协议\"）是您（个人或单一实体）与软件作者之间就上述软件产品达成的法律协议。\n\n",
        "安装、复制或以其他方式使用本软件，即表示您同意受本协议条款的约束。如果您不同意本协议的条款，请不要安装或使用本软件。\n\n",
        "1. 许可授予\n",
        "   您可以在单台计算机上安装和使用本软件的一份副本。\n\n",
        "2. 其他权利和限制说明\n",
        "   - 不得对本软件进行反向工程、反编译或反汇编。\n",
        "   - 本软件按\"现状\"提供，不提供任何形式的保证。\n\n",
        "3. 版权\n",
        "   本软件的所有所有权和版权均归软件作者所有。\n\n",
        "4. 无担保\n",
        "   本软件按\"现状\"提供，不提供任何明示或暗示的担保。\n\n",
        "5. 责任限制\n",
        "   在任何情况下，作者均不对因使用本软件而产生的任何损害承担责任。\n"
    )
    .to_string()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CompressionMethod {
    Store,
    #[default]
    Zlib,
    Brotli,
}

impl CompressionMethod {
    /// Parse an Inno Setup / ForgePack `Compression=` directive into `(CompressionMethod, level)`.
    pub fn from_iss_str(spec: &str) -> (Self, u32) {
        let lower = spec.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return (Self::Zlib, 6);
        }
        let mut parts = lower.splitn(2, '/');
        let algo = parts.next().unwrap_or("zlib").trim();
        let opt = parts.next().unwrap_or("").trim();

        match algo {
            "none" | "store" => (Self::Store, 0),
            "brotli" | "lzma" | "lzma2" | "ultra" => {
                let q = match opt {
                    "fast" | "min" => 4,
                    "max" | "ultra" | "ultra64" => 9,
                    "" => {
                        if algo == "ultra" {
                            9
                        } else {
                            6
                        }
                    }
                    num => num.parse::<u32>().unwrap_or(6).clamp(1, 11),
                };
                (Self::Brotli, q)
            }
            _ => {
                let lvl = match opt {
                    "fast" | "min" => 1,
                    "max" | "best" => 9,
                    "" => 6,
                    num => num.parse::<u32>().unwrap_or(6).clamp(1, 9),
                };
                (Self::Zlib, lvl)
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SetupSection {
    pub app_name: String,
    pub app_version: String,
    pub app_publisher: String,
    pub app_publisher_url: String,
    pub default_dir_name: String,
    pub default_group_name: String,
    pub uninstall_display_icon: String,
    pub setup_icon_file: String,
    pub compression: String,
    pub output_dir: String,
    pub output_base_filename: String,
    pub license_text: String,
    pub privileges_required: String,
    pub wizard_style: String,
    pub solid_compression: bool,
    pub disk_spanning: bool,
    pub disk_slice_size: u64,
    pub sign_tool: String,
    pub setup_theme: String,
    pub setup_accent: String,
    pub setup_font: String,
}

impl Default for SetupSection {
    fn default() -> Self {
        Self {
            app_name: "我的程序".to_string(),
            app_version: "1.0".to_string(),
            app_publisher: "我的公司".to_string(),
            app_publisher_url: String::new(),
            default_dir_name: r"{autopf}\我的程序".to_string(),
            default_group_name: "我的程序".to_string(),
            uninstall_display_icon: r"{app}\MyProg.exe".to_string(),
            setup_icon_file: String::new(),
            compression: "zlib".to_string(),
            output_dir: ".".to_string(),
            output_base_filename: String::new(),
            license_text: default_license_text(),
            privileges_required: "lowest".to_string(),
            wizard_style: "modern".to_string(),
            solid_compression: true,
            disk_spanning: false,
            disk_slice_size: DEFAULT_DISK_SLICE_SIZE,
            sign_tool: String::new(),
            setup_theme: String::new(),
            setup_accent: String::new(),
            setup_font: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct FileEntry {
    pub source: String,
    pub dest_dir: String,
    pub dest_name: String,
    pub flags: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct IconEntry {
    pub name: String,
    pub filename: String,
    pub parameters: String,
    pub working_dir: String,
    pub icon_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct RegistryEntry {
    pub root: String,
    pub subkey: String,
    pub value_type: String,
    pub value_name: String,
    pub value_data: String,
    pub flags: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct RunEntry {
    pub filename: String,
    pub parameters: String,
    pub working_dir: String,
    pub description: String,
    pub flags: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct SetupScript {
    pub setup: SetupSection,
    pub files: Vec<FileEntry>,
    pub icons: Vec<IconEntry>,
    pub registry: Vec<RegistryEntry>,
    pub run: Vec<RunEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchiveFileMeta {
    pub rel_path: String,
    pub size: u64,
    pub crc32: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VolumeMeta {
    pub filename: String,
    pub size: u64,
    pub crc32: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstallerPayloadConfig {
    pub setup: SetupSection,
    pub icons: Vec<IconEntry>,
    pub registry: Vec<RegistryEntry>,
    pub run: Vec<RunEntry>,
    pub files_meta: Vec<ArchiveFileMeta>,
    pub total_uncompressed_size: u64,
    #[serde(default)]
    pub compression_method: CompressionMethod,
    #[serde(default)]
    pub volumes: Vec<VolumeMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UninstallManifest {
    pub app_name: String,
    pub app_version: String,
    pub publisher: String,
    pub install_dir: String,
    pub installed_files: Vec<String>,
    pub shortcuts: Vec<String>,
    pub registry_subkey: String,
}
