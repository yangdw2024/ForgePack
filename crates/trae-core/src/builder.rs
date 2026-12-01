use crate::archive::{pack_solid_archive_with_method, VolumeSliceWriter};
use crate::footer::{
    extract_pure_stub_bytes, PackageFooter, MAGIC_INSTALLER, MAGIC_UNINSTALLER,
};
use crate::model::{
    CompressionMethod, InstallerPayloadConfig, SetupScript, UninstallManifest, VolumeMeta,
    AUTO_SPAN_PE_LIMIT, DEFAULT_DISK_SLICE_SIZE,
};
use crate::pe_resource::{inject_ico_into_pe, inject_uac_manifest_into_pe};
use anyhow::{bail, Context, Result};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct BuildReport {
    pub output_path: PathBuf,
    pub stub_path: PathBuf,
    pub file_count: usize,
    pub uncompressed_size: u64,
    pub compressed_size: u64,
    pub total_exe_size: u64,
    pub compression_method: CompressionMethod,
    pub volumes: Vec<VolumeMeta>,
}

pub struct InstallerBuilder;

impl InstallerBuilder {
    pub fn find_stub_path(explicit: Option<&Path>) -> Result<PathBuf> {
        let mut candidates = Vec::new();
        if let Some(p) = explicit {
            candidates.push(p.to_path_buf());
        }
        for stub_name in ["forge-stub.exe", "trae-stub.exe"] {
            if let Ok(curr_exe) = std::env::current_exe() {
                if let Some(exe_dir) = curr_exe.parent() {
                    candidates.push(exe_dir.join(stub_name));
                    candidates.push(exe_dir.join("runtime").join(stub_name));
                    candidates.push(exe_dir.join("release").join(stub_name));
                }
            }
            if let Ok(cwd) = std::env::current_dir() {
                candidates.push(cwd.join(stub_name));
                candidates.push(cwd.join("target").join("release").join(stub_name));
                candidates.push(cwd.join("target").join("debug").join(stub_name));
                candidates.push(cwd.join("release").join(stub_name));
            }
            let manifest_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..");
            candidates.push(manifest_root.join("target").join("release").join(stub_name));
            candidates.push(manifest_root.join("target").join("debug").join(stub_name));
            candidates.push(manifest_root.join("release").join(stub_name));
        }

        for c in &candidates {
            if c.is_file() {
                return Ok(c.clone());
            }
        }
        bail!(
            "Could not locate forge-stub.exe. Searched: {:?}",
            candidates
        );
    }

    pub fn resolve_output_path(
        script: &SetupScript,
        base_dir: &Path,
        explicit_output_path: Option<&Path>,
    ) -> PathBuf {
        if let Some(p) = explicit_output_path {
            return p.to_path_buf();
        }
        let out_dir_raw = if script.setup.output_dir.trim().is_empty() {
            "."
        } else {
            script.setup.output_dir.trim()
        };
        let out_dir_path = Path::new(out_dir_raw);
        let resolved_dir = if out_dir_path.is_absolute() {
            out_dir_path.to_path_buf()
        } else {
            base_dir.join(out_dir_path)
        };
        let base_name = if !script.setup.output_base_filename.trim().is_empty() {
            script.setup.output_base_filename.trim().to_string()
        } else {
            format!("{} Setup {}", script.setup.app_name, script.setup.app_version)
        };
        let file_name = if base_name.to_ascii_lowercase().ends_with(".exe") {
            base_name
        } else {
            format!("{}.exe", base_name)
        };
        resolved_dir.join(file_name)
    }

    pub fn build(
        script: &SetupScript,
        base_dir: &Path,
        explicit_output_path: Option<&Path>,
        explicit_stub_path: Option<&Path>,
    ) -> Result<BuildReport> {
        let stub_path = Self::find_stub_path(explicit_stub_path)?;
        let pure_stub = extract_pure_stub_bytes(&stub_path)
            .with_context(|| format!("Failed to read stub from {:?}", stub_path))?;

        let output_path = Self::resolve_output_path(script, base_dir, explicit_output_path);
        let out_dir = output_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        fs::create_dir_all(&out_dir)?;

        let exe_stem = output_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Setup")
            .to_string();

        let (compression_method, compression_level) =
            CompressionMethod::from_iss_str(&script.setup.compression);
        let slice_size = if script.setup.disk_slice_size >= 64 * 1024 {
            script.setup.disk_slice_size
        } else {
            DEFAULT_DISK_SLICE_SIZE
        };

        // Write pure stub first and perform optional PE resource updates (Icon & UAC Manifest)
        // BEFORE appending payload/footer so Win32 BeginUpdateResourceW operates on a clean PE.
        fs::write(&output_path, &pure_stub)?;

        if !script.setup.setup_icon_file.trim().is_empty() {
            let raw_ico = Path::new(script.setup.setup_icon_file.trim());
            let ico_path = if raw_ico.is_absolute() || raw_ico.exists() {
                raw_ico.to_path_buf()
            } else {
                base_dir.join(raw_ico)
            };
            inject_ico_into_pe(&output_path, &ico_path)?;
        }

        if matches!(
            script.setup.privileges_required.trim().to_ascii_lowercase().as_str(),
            "admin" | "poweruser" | "highest"
        ) {
            inject_uac_manifest_into_pe(&output_path, &script.setup.privileges_required)?;
        }

        let stub_final_len = fs::metadata(&output_path)?.len();

        // Mode A: Explicit DiskSpanning=yes -> stream directly into <stem>-1.bin, <stem>-2.bin, ...
        // (zero temporary archive file, constant ~64 KB RAM, supports 50 GB+ payloads cleanly).
        if script.setup.disk_spanning {
            let slice_writer = VolumeSliceWriter::new(out_dir.clone(), exe_stem, slice_size);
            let (slice_writer, files_meta, total_uncompressed_size) =
                pack_solid_archive_with_method(
                    &script.files,
                    base_dir,
                    compression_method,
                    compression_level,
                    slice_writer,
                )?;
            let (volumes, total_compressed_size) = slice_writer.finish()?;

            let payload_config = InstallerPayloadConfig {
                setup: script.setup.clone(),
                icons: script.icons.clone(),
                registry: script.registry.clone(),
                run: script.run.clone(),
                files_meta: files_meta.clone(),
                total_uncompressed_size,
                compression_method,
                volumes: volumes.clone(),
            };
            let config_json = serde_json::to_vec(&payload_config)?;
            let footer = PackageFooter::new(
                stub_final_len,
                config_json.len() as u64,
                0,
                MAGIC_INSTALLER,
            );

            {
                let mut out_file = BufWriter::new(OpenOptions::new().append(true).open(&output_path)?);
                out_file.write_all(&config_json)?;
                out_file.write_all(&footer.to_bytes())?;
                out_file.flush()?;
            }

            run_sign_tool_if_configured(&script.setup.sign_tool, &output_path)?;
            let total_exe_size = fs::metadata(&output_path)?.len();
            return Ok(BuildReport {
                output_path,
                stub_path,
                file_count: files_meta.len(),
                uncompressed_size: total_uncompressed_size,
                compressed_size: total_compressed_size,
                total_exe_size,
                compression_method,
                volumes,
            });
        }

        // Mode B: Default single-file mode, with automatic safety promotion to multi-volume
        // spanning if compressed payload exceeds AUTO_SPAN_PE_LIMIT (1.5 GiB).
        let unique_tag = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_archive_path = std::env::temp_dir().join(format!(
            "forgepack_pkg_{}_{}.stream",
            std::process::id(),
            unique_tag
        ));

        let build_res = (|| -> Result<BuildReport> {
            let (files_meta, total_uncompressed_size) = {
                let temp_file = File::create(&temp_archive_path)?;
                let (_f, metas, total) = pack_solid_archive_with_method(
                    &script.files,
                    base_dir,
                    compression_method,
                    compression_level,
                    temp_file,
                )?;
                (metas, total)
            };

            let archive_size = fs::metadata(&temp_archive_path)?.len();

            if archive_size > AUTO_SPAN_PE_LIMIT {
                // Auto-promote to multi-volume spanning to prevent exceeding Windows 2GB/4GB PE limit
                let mut slice_writer =
                    VolumeSliceWriter::new(out_dir.clone(), exe_stem, slice_size);
                {
                    let mut src = File::open(&temp_archive_path)?;
                    io::copy(&mut src, &mut slice_writer)?;
                }
                let (volumes, total_compressed_size) = slice_writer.finish()?;

                let payload_config = InstallerPayloadConfig {
                    setup: script.setup.clone(),
                    icons: script.icons.clone(),
                    registry: script.registry.clone(),
                    run: script.run.clone(),
                    files_meta: files_meta.clone(),
                    total_uncompressed_size,
                    compression_method,
                    volumes: volumes.clone(),
                };
                let config_json = serde_json::to_vec(&payload_config)?;
                let footer = PackageFooter::new(
                    stub_final_len,
                    config_json.len() as u64,
                    0,
                    MAGIC_INSTALLER,
                );
                {
                    let mut out_file =
                        BufWriter::new(OpenOptions::new().append(true).open(&output_path)?);
                    out_file.write_all(&config_json)?;
                    out_file.write_all(&footer.to_bytes())?;
                    out_file.flush()?;
                }
                run_sign_tool_if_configured(&script.setup.sign_tool, &output_path)?;
                let total_exe_size = fs::metadata(&output_path)?.len();
                return Ok(BuildReport {
                    output_path,
                    stub_path,
                    file_count: files_meta.len(),
                    uncompressed_size: total_uncompressed_size,
                    compressed_size: total_compressed_size,
                    total_exe_size,
                    compression_method,
                    volumes,
                });
            }

            // Standard single-file PE overlay
            let payload_config = InstallerPayloadConfig {
                setup: script.setup.clone(),
                icons: script.icons.clone(),
                registry: script.registry.clone(),
                run: script.run.clone(),
                files_meta: files_meta.clone(),
                total_uncompressed_size,
                compression_method,
                volumes: Vec::new(),
            };
            let config_json = serde_json::to_vec(&payload_config)?;
            let footer = PackageFooter::new(
                stub_final_len,
                config_json.len() as u64,
                archive_size,
                MAGIC_INSTALLER,
            );

            {
                let mut out_file =
                    BufWriter::new(OpenOptions::new().append(true).open(&output_path)?);
                out_file.write_all(&config_json)?;
                let mut temp_read = File::open(&temp_archive_path)?;
                io::copy(&mut temp_read, &mut out_file)?;
                out_file.write_all(&footer.to_bytes())?;
                out_file.flush()?;
            }

            run_sign_tool_if_configured(&script.setup.sign_tool, &output_path)?;
            let total_exe_size = fs::metadata(&output_path)?.len();
            Ok(BuildReport {
                output_path,
                stub_path,
                file_count: files_meta.len(),
                uncompressed_size: total_uncompressed_size,
                compressed_size: archive_size,
                total_exe_size,
                compression_method,
                volumes: Vec::new(),
            })
        })();

        let _ = fs::remove_file(&temp_archive_path);
        build_res
    }
}

fn run_sign_tool_if_configured(sign_tool: &str, exe_path: &Path) -> Result<()> {
    let trimmed = sign_tool.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let quoted_exe = format!("\"{}\"", exe_path.display());
    let cmd_line = if trimmed.contains("$f") {
        trimmed.replace("$f", &quoted_exe)
    } else {
        format!("{} {}", trimmed, quoted_exe)
    };

    #[cfg(windows)]
    let status = Command::new("cmd.exe").args(["/C", &cmd_line]).status()?;
    #[cfg(not(windows))]
    let status = Command::new("sh").args(["-c", &cmd_line]).status()?;

    if !status.success() {
        bail!("SignTool command failed with exit status {:?}: {}", status, cmd_line);
    }
    Ok(())
}

pub fn read_installer_payload(exe_path: &Path) -> Result<(PackageFooter, InstallerPayloadConfig)> {
    let mut file = File::open(exe_path)?;
    let Some(footer) = PackageFooter::read_from_file(&mut file)? else {
        bail!("Executable {:?} does not contain a ForgePack package footer", exe_path);
    };
    if !footer.is_installer() {
        bail!("Executable {:?} is not an installer package", exe_path);
    }

    file.seek(SeekFrom::Start(footer.config_offset))?;
    let mut config_bytes = vec![0u8; usize::try_from(footer.config_size)?];
    file.read_exact(&mut config_bytes)?;
    let config: InstallerPayloadConfig = serde_json::from_slice(&config_bytes)?;
    Ok((footer, config))
}

pub fn read_uninstaller_manifest(exe_path: &Path) -> Result<(PackageFooter, UninstallManifest)> {
    let mut file = File::open(exe_path)?;
    let Some(footer) = PackageFooter::read_from_file(&mut file)? else {
        bail!("Executable {:?} does not contain a ForgePack uninstaller footer", exe_path);
    };
    if !footer.is_uninstaller() {
        bail!("Executable {:?} is not an uninstaller package", exe_path);
    }

    file.seek(SeekFrom::Start(footer.config_offset))?;
    let mut config_bytes = vec![0u8; usize::try_from(footer.config_size)?];
    file.read_exact(&mut config_bytes)?;
    let manifest: UninstallManifest = serde_json::from_slice(&config_bytes)?;
    Ok((footer, manifest))
}

pub fn write_uninstaller_exe(
    current_exe: &Path,
    target_unins_path: &Path,
    manifest: &UninstallManifest,
) -> Result<()> {
    let pure_stub = extract_pure_stub_bytes(current_exe)?;
    let manifest_json = serde_json::to_vec(manifest)?;

    if let Some(parent) = target_unins_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let footer = PackageFooter::new(
        pure_stub.len() as u64,
        manifest_json.len() as u64,
        0,
        MAGIC_UNINSTALLER,
    );

    let mut out = BufWriter::new(File::create(target_unins_path)?);
    out.write_all(&pure_stub)?;
    out.write_all(&manifest_json)?;
    out.write_all(&footer.to_bytes())?;
    out.flush()?;
    Ok(())
}
