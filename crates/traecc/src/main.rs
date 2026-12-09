use anyhow::{bail, Result};
use clap::Parser;
use std::path::PathBuf;
use std::time::Instant;
use trae_core::{InstallerBuilder, IssParser};

#[derive(Parser, Debug)]
#[command(
    name = "forgecc",
    about = "ForgePack Native Command-Line Compiler v3.1",
    version = env!("CARGO_PKG_VERSION"),
    disable_version_flag = true
)]
struct Cli {
    /// Path to the .iss script file
    script: PathBuf,

    /// Output directory
    #[arg(short = 'O', long = "output-dir")]
    output_dir: Option<PathBuf>,

    /// Output filename
    #[arg(short = 'F', long = "output-name")]
    output_name: Option<String>,

    /// Explicit path to forge-stub.exe
    #[arg(long = "stub")]
    stub: Option<PathBuf>,

    /// Override compression method (store, zlib, zlib/9, brotli, brotli/max)
    #[arg(short = 'C', long = "compression")]
    compression: Option<String>,

    /// Enable multi-volume disk spanning for multi-GB payloads
    #[arg(long = "disk-spanning")]
    disk_spanning: bool,

    /// Slice size in bytes (supports suffixes like 1500M, 2G) when disk spanning is enabled
    #[arg(long = "slice-size")]
    slice_size: Option<String>,

    /// Custom .ico file to inject into the output installer EXE
    #[arg(long = "icon")]
    icon: Option<PathBuf>,

    /// External SignTool command (use $f as placeholder for the output EXE path)
    #[arg(long = "sign-tool")]
    sign_tool: Option<String>,

    /// Wizard UI theme preset (e.g. linear-charcoal, apple-light, catppuccin-mocha, nord-frost)
    #[arg(long = "theme")]
    theme: Option<String>,

    /// Wizard accent color preset (default, indigo, ocean, emerald, rose, amber, violet)
    #[arg(long = "accent")]
    accent: Option<String>,

    /// Wizard font preset (modern-yahei, fluent-segoe, scientific-arial, dengxian, humanist-kai, editorial-serif, geek-mono)
    #[arg(long = "font")]
    font: Option<String>,

    /// Quiet mode
    #[arg(short = 'Q', long = "quiet")]
    quiet: bool,

    /// Verbose mode
    #[arg(short = 'V', long = "verbose")]
    verbose: bool,

    /// Print version
    #[arg(long = "version", action = clap::ArgAction::Version)]
    _version: (),
}

fn main() {
    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        eprintln!("Error: {:#}", err);
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    if !cli.script.is_file() {
        bail!("Script file not found: {}", cli.script.display());
    }

    if !cli.quiet {
        println!("ForgePack Native Compiler v{} (Rust)", env!("CARGO_PKG_VERSION"));
        println!("Compiling script: {}", cli.script.display());
    }

    let start = Instant::now();
    let cwd = std::env::current_dir()?;
    let abs_script = if cli.script.is_absolute() {
        cli.script.clone()
    } else {
        cwd.join(&cli.script)
    };
    let base_dir = abs_script
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| cwd.clone());

    let mut script = IssParser::parse_file(&abs_script)?;

    if let Some(ref out_name) = cli.output_name {
        script.setup.output_base_filename = out_name.clone();
    }
    if let Some(ref out_dir) = cli.output_dir {
        let abs_out_dir = if out_dir.is_absolute() {
            out_dir.clone()
        } else {
            cwd.join(out_dir)
        };
        script.setup.output_dir = abs_out_dir.to_string_lossy().into_owned();
    }
    if let Some(ref comp) = cli.compression {
        script.setup.compression = comp.clone();
    }
    if cli.disk_spanning {
        script.setup.disk_spanning = true;
    }
    if let Some(ref slice_raw) = cli.slice_size {
        if let Some(bytes) = parse_cli_size(slice_raw) {
            script.setup.disk_slice_size = bytes.max(64 * 1024);
        }
    }
    if let Some(ref ico) = cli.icon {
        let abs_ico = if ico.is_absolute() {
            ico.clone()
        } else {
            cwd.join(ico)
        };
        script.setup.setup_icon_file = abs_ico.to_string_lossy().into_owned();
    }
    if let Some(ref sign) = cli.sign_tool {
        script.setup.sign_tool = sign.clone();
    }
    if let Some(ref theme) = cli.theme {
        script.setup.setup_theme = theme.clone();
    }
    if let Some(ref accent) = cli.accent {
        script.setup.setup_accent = accent.clone();
    }
    if let Some(ref font) = cli.font {
        script.setup.setup_font = font.clone();
    }

    let report = InstallerBuilder::build(&script, &base_dir, None, cli.stub.as_deref())?;
    let elapsed = start.elapsed();

    if !cli.quiet {
        let mode_label = if report.volumes.is_empty() {
            "single-file installer"
        } else {
            "multi-volume installer"
        };
        println!("Successfully compiled {}:", mode_label);
        println!("  Output EXE       : {}", report.output_path.display());
        if cli.verbose {
            println!("  Stub Base        : {}", report.stub_path.display());
        }
        println!("  Compression      : {:?}", report.compression_method);
        println!("  Files Packed     : {}", report.file_count);
        println!(
            "  Uncompressed Size: {} bytes ({:.2} MB)",
            report.uncompressed_size,
            report.uncompressed_size as f64 / (1024.0 * 1024.0)
        );
        println!(
            "  Archive Size     : {} bytes ({:.2} MB)",
            report.compressed_size,
            report.compressed_size as f64 / (1024.0 * 1024.0)
        );
        if !report.volumes.is_empty() {
            println!("  Volume Slices    : {} file(s)", report.volumes.len());
            for v in &report.volumes {
                println!("    - {} ({} bytes)", v.filename, v.size);
            }
        }
        println!(
            "  Final EXE Size   : {} bytes ({:.2} MB)",
            report.total_exe_size,
            report.total_exe_size as f64 / (1024.0 * 1024.0)
        );
        println!("  Time Elapsed     : {:.3}s", elapsed.as_secs_f64());
    }

    Ok(())
}

fn parse_cli_size(raw: &str) -> Option<u64> {
    let s = raw.trim().to_ascii_uppercase();
    if let Some(num) = s.strip_suffix("GB").or_else(|| s.strip_suffix('G')) {
        return num.trim().parse::<u64>().ok().map(|v| v.saturating_mul(1024 * 1024 * 1024));
    }
    if let Some(num) = s.strip_suffix("MB").or_else(|| s.strip_suffix('M')) {
        return num.trim().parse::<u64>().ok().map(|v| v.saturating_mul(1024 * 1024));
    }
    if let Some(num) = s.strip_suffix("KB").or_else(|| s.strip_suffix('K')) {
        return num.trim().parse::<u64>().ok().map(|v| v.saturating_mul(1024));
    }
    s.parse::<u64>().ok()
}
