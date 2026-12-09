use crate::model::{ArchiveFileMeta, CompressionMethod, FileEntry, VolumeMeta};
use anyhow::{bail, Context, Result};
use crc32fast::Hasher;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use walkdir::WalkDir;

const IO_BUF_SIZE: usize = 64 * 1024;

/// Streaming writer that splits an arbitrarily large archive stream (tens of GB+)
/// into fixed-size `.bin` volume slices on disk with constant ~64 KB memory usage
/// and per-volume CRC32 checksums.
pub struct VolumeSliceWriter {
    out_dir: PathBuf,
    base_name: String,
    slice_size: u64,
    volume_index: usize,
    current_file: Option<BufWriter<File>>,
    current_filename: String,
    current_written: u64,
    current_hasher: Hasher,
    volumes: Vec<VolumeMeta>,
    total_written: u64,
}

impl VolumeSliceWriter {
    pub fn new(out_dir: PathBuf, base_name: String, slice_size: u64) -> Self {
        Self {
            out_dir,
            base_name,
            slice_size: slice_size.max(64 * 1024),
            volume_index: 0,
            current_file: None,
            current_filename: String::new(),
            current_written: 0,
            current_hasher: Hasher::new(),
            volumes: Vec::new(),
            total_written: 0,
        }
    }

    fn open_next_volume(&mut self) -> io::Result<()> {
        self.close_current_volume()?;
        self.volume_index += 1;
        let filename = format!("{}-{}.bin", self.base_name, self.volume_index);
        let full_path = self.out_dir.join(&filename);
        let file = File::create(&full_path)?;
        self.current_file = Some(BufWriter::with_capacity(IO_BUF_SIZE, file));
        self.current_filename = filename;
        self.current_written = 0;
        self.current_hasher = Hasher::new();
        Ok(())
    }

    fn close_current_volume(&mut self) -> io::Result<()> {
        if let Some(mut writer) = self.current_file.take() {
            writer.flush()?;
            let crc = std::mem::replace(&mut self.current_hasher, Hasher::new()).finalize();
            self.volumes.push(VolumeMeta {
                filename: std::mem::take(&mut self.current_filename),
                size: self.current_written,
                crc32: crc,
            });
            self.current_written = 0;
        }
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<(Vec<VolumeMeta>, u64)> {
        self.close_current_volume()?;
        Ok((self.volumes, self.total_written))
    }
}

impl Write for VolumeSliceWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.current_file.is_none() || self.current_written >= self.slice_size {
            self.open_next_volume()?;
        }
        let avail = usize::try_from(self.slice_size - self.current_written).unwrap_or(buf.len());
        let to_write = buf.len().min(avail);
        if let Some(ref mut writer) = self.current_file {
            writer.write_all(&buf[..to_write])?;
        }
        self.current_hasher.update(&buf[..to_write]);
        self.current_written += to_write as u64;
        self.total_written += to_write as u64;
        Ok(to_write)
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(ref mut writer) = self.current_file {
            writer.flush()?;
        }
        Ok(())
    }
}

/// Streaming reader that seamlessly chains multi-volume `.bin` slices in constant RAM
/// and validates every volume's size and CRC32 as it completes.
pub struct MultiVolumeReader {
    base_dir: PathBuf,
    volumes: Vec<VolumeMeta>,
    next_idx: usize,
    current_file: Option<BufReader<File>>,
    current_meta: Option<VolumeMeta>,
    current_read: u64,
    current_hasher: Hasher,
}

impl MultiVolumeReader {
    pub fn new(base_dir: PathBuf, volumes: Vec<VolumeMeta>) -> Self {
        Self {
            base_dir,
            volumes,
            next_idx: 0,
            current_file: None,
            current_meta: None,
            current_read: 0,
            current_hasher: Hasher::new(),
        }
    }

    fn finish_current_volume(&mut self) -> io::Result<()> {
        if let Some(meta) = self.current_meta.take() {
            self.current_file = None;
            let actual_crc = std::mem::replace(&mut self.current_hasher, Hasher::new()).finalize();
            if self.current_read != meta.size {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    format!(
                        "Volume '{}' size mismatch: expected {}, read {}",
                        meta.filename, meta.size, self.current_read
                    ),
                ));
            }
            if actual_crc != meta.crc32 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Volume '{}' CRC32 mismatch: expected {:#010x}, got {:#010x}",
                        meta.filename, meta.crc32, actual_crc
                    ),
                ));
            }
            self.current_read = 0;
        }
        Ok(())
    }

    fn open_next_volume(&mut self) -> io::Result<bool> {
        self.finish_current_volume()?;
        if self.next_idx >= self.volumes.len() {
            return Ok(false);
        }
        let meta = self.volumes[self.next_idx].clone();
        self.next_idx += 1;
        let path = self.base_dir.join(&meta.filename);
        let file = File::open(&path).map_err(|e| {
            io::Error::new(
                e.kind(),
                format!("Missing installer volume '{}': {}", path.display(), e),
            )
        })?;
        self.current_file = Some(BufReader::with_capacity(IO_BUF_SIZE, file));
        self.current_meta = Some(meta);
        self.current_read = 0;
        self.current_hasher = Hasher::new();
        Ok(true)
    }
}

impl Read for MultiVolumeReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if self.current_file.is_none() && !self.open_next_volume()? {
                return Ok(0);
            }
            if let Some(ref mut reader) = self.current_file {
                let n = reader.read(buf)?;
                if n > 0 {
                    self.current_hasher.update(&buf[..n]);
                    self.current_read += n as u64;
                    return Ok(n);
                }
            }
            // Current volume reached EOF; verify CRC32 and advance to next volume
            self.finish_current_volume()?;
        }
    }
}

/// Backward-compatible zlib solid packer (compression level 9).
pub fn pack_solid_archive<W: Write>(
    files: &[FileEntry],
    base_dir: &Path,
    archive_out: W,
) -> Result<(Vec<ArchiveFileMeta>, u64)> {
    let (_w, metas, total) = pack_solid_archive_with_method(
        files,
        base_dir,
        CompressionMethod::Zlib,
        9,
        archive_out,
    )?;
    Ok((metas, total))
}

/// Stream all configured files and directories into a single solid archive stream
/// using the selected compression algorithm (`Store`, `Zlib`, or `Brotli`), returning
/// the underlying writer `W` so callers (such as `VolumeSliceWriter`) can finalize it.
pub fn pack_solid_archive_with_method<W: Write>(
    files: &[FileEntry],
    base_dir: &Path,
    method: CompressionMethod,
    level: u32,
    archive_out: W,
) -> Result<(W, Vec<ArchiveFileMeta>, u64)> {
    match method {
        CompressionMethod::Store => {
            let mut writer = BufWriter::with_capacity(IO_BUF_SIZE, archive_out);
            let (metas, total) = stream_entries_into_writer(files, base_dir, &mut writer)?;
            writer.flush()?;
            let inner = writer.into_inner().map_err(|e| e.into_error())?;
            Ok((inner, metas, total))
        }
        CompressionMethod::Zlib => {
            let mut encoder = ZlibEncoder::new(
                BufWriter::with_capacity(IO_BUF_SIZE, archive_out),
                Compression::new(level.clamp(1, 9)),
            );
            let (metas, total) = stream_entries_into_writer(files, base_dir, &mut encoder)?;
            let mut buf_writer = encoder.finish()?;
            buf_writer.flush()?;
            let inner = buf_writer.into_inner().map_err(|e| e.into_error())?;
            Ok((inner, metas, total))
        }
        CompressionMethod::Brotli => {
            #[cfg(feature = "compress")]
            {
                let mut encoder = brotli::CompressorWriter::new(
                    BufWriter::with_capacity(IO_BUF_SIZE, archive_out),
                    IO_BUF_SIZE,
                    level.clamp(1, 11),
                    22,
                );
                let (metas, total) = stream_entries_into_writer(files, base_dir, &mut encoder)?;
                encoder.flush()?;
                let mut buf_writer = encoder.into_inner();
                buf_writer.flush()?;
                let inner = buf_writer.into_inner().map_err(|e| e.into_error())?;
                Ok((inner, metas, total))
            }
            #[cfg(not(feature = "compress"))]
            {
                bail!("Brotli compression requires the 'compress' feature on trae-core")
            }
        }
    }
}

/// Backward-compatible zlib solid extractor.
pub fn extract_solid_archive<R, F>(
    archive_reader: R,
    files_meta: &[ArchiveFileMeta],
    install_dir: &Path,
    on_progress: F,
) -> Result<Vec<String>>
where
    R: Read,
    F: FnMut(usize, usize, &str),
{
    extract_solid_archive_with_method(
        archive_reader,
        CompressionMethod::Zlib,
        files_meta,
        install_dir,
        on_progress,
    )
}

/// Extract a solid archive stream (`Store`, `Zlib`, or `Brotli`) into `install_dir`,
/// verifying exact file sizes and per-file CRC32 checksums in constant RAM.
pub fn extract_solid_archive_with_method<R, F>(
    archive_reader: R,
    method: CompressionMethod,
    files_meta: &[ArchiveFileMeta],
    install_dir: &Path,
    on_progress: F,
) -> Result<Vec<String>>
where
    R: Read,
    F: FnMut(usize, usize, &str),
{
    match method {
        CompressionMethod::Store => {
            let mut reader = BufReader::with_capacity(IO_BUF_SIZE, archive_reader);
            extract_from_decoder(&mut reader, files_meta, install_dir, on_progress)
        }
        CompressionMethod::Zlib => {
            let mut decoder = ZlibDecoder::new(BufReader::with_capacity(IO_BUF_SIZE, archive_reader));
            let res = extract_from_decoder(&mut decoder, files_meta, install_dir, on_progress)?;
            let _ = io::copy(&mut decoder, &mut io::sink());
            Ok(res)
        }
        CompressionMethod::Brotli => {
            let mut decoder = brotli_decompressor::Decompressor::new(
                BufReader::with_capacity(IO_BUF_SIZE, archive_reader),
                IO_BUF_SIZE,
            );
            let res = extract_from_decoder(&mut decoder, files_meta, install_dir, on_progress)?;
            let _ = io::copy(&mut decoder, &mut io::sink());
            Ok(res)
        }
    }
}

fn stream_entries_into_writer<W: Write>(
    files: &[FileEntry],
    base_dir: &Path,
    writer: &mut W,
) -> Result<(Vec<ArchiveFileMeta>, u64)> {
    let mut metas = Vec::new();
    let mut total_bytes: u64 = 0;

    for entry in files {
        let src_path = resolve_source_path(&entry.source, base_dir);
        if !src_path.exists() {
            continue;
        }
        let rel_dest = compute_rel_dest(&entry.dest_dir);

        if src_path.is_file() {
            let file_name = if !entry.dest_name.is_empty() {
                entry.dest_name.clone()
            } else {
                src_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file.bin")
                    .to_string()
            };
            let rel_path = join_archive_rel(&rel_dest, &file_name);
            let meta = stream_file_into_writer(&src_path, &rel_path, writer)?;
            total_bytes = total_bytes.saturating_add(meta.size);
            metas.push(meta);
        } else if src_path.is_dir() {
            let sub_base = if !entry.dest_name.is_empty() {
                join_archive_rel(&rel_dest, &entry.dest_name)
            } else {
                rel_dest.clone()
            };

            for walk_res in WalkDir::new(&src_path) {
                let walk_entry = walk_res?;
                if !walk_entry.file_type().is_file() {
                    continue;
                }
                let item_path = walk_entry.path();
                let rel_in_dir = item_path
                    .strip_prefix(&src_path)
                    .with_context(|| format!("Failed to strip prefix for {:?}", item_path))?;
                let rel_str = path_to_slash_string(rel_in_dir);
                let rel_path = join_archive_rel(&sub_base, &rel_str);
                let meta = stream_file_into_writer(item_path, &rel_path, writer)?;
                total_bytes = total_bytes.saturating_add(meta.size);
                metas.push(meta);
            }
        }
    }

    Ok((metas, total_bytes))
}

fn extract_from_decoder<R, F>(
    decoder: &mut R,
    files_meta: &[ArchiveFileMeta],
    install_dir: &Path,
    mut on_progress: F,
) -> Result<Vec<String>>
where
    R: Read,
    F: FnMut(usize, usize, &str),
{
    fs::create_dir_all(install_dir)?;
    let mut installed_files = Vec::with_capacity(files_meta.len());
    let total = files_meta.len();
    let mut buf = vec![0u8; IO_BUF_SIZE];

    for (idx, meta) in files_meta.iter().enumerate() {
        let rel_path = sanitize_relative_path(&meta.rel_path)?;
        let out_path = install_dir.join(&rel_path);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut out_file = BufWriter::with_capacity(
            IO_BUF_SIZE,
            File::create(&out_path)
                .with_context(|| format!("Failed to create output file {:?}", out_path))?,
        );
        let mut hasher = Hasher::new();
        let mut remaining = meta.size;

        while remaining > 0 {
            let to_read = usize::try_from(remaining.min(buf.len() as u64)).unwrap_or(buf.len());
            let n = decoder.read(&mut buf[..to_read])?;
            if n == 0 {
                bail!(
                    "Unexpected EOF while extracting '{}' (remaining {} bytes)",
                    meta.rel_path,
                    remaining
                );
            }
            out_file.write_all(&buf[..n])?;
            hasher.update(&buf[..n]);
            remaining -= n as u64;
        }
        out_file.flush()?;

        let actual_crc = hasher.finalize();
        if actual_crc != meta.crc32 {
            bail!(
                "CRC32 mismatch for '{}': expected {:#010x}, got {:#010x}",
                meta.rel_path,
                meta.crc32,
                actual_crc
            );
        }

        installed_files.push(meta.rel_path.replace('/', "\\"));
        on_progress(idx + 1, total, &meta.rel_path);
    }

    Ok(installed_files)
}

fn stream_file_into_writer<W: Write>(
    src_path: &Path,
    rel_path: &str,
    writer: &mut W,
) -> Result<ArchiveFileMeta> {
    let mut file = BufReader::with_capacity(IO_BUF_SIZE, File::open(src_path)?);
    let mut hasher = Hasher::new();
    let mut buf = [0u8; IO_BUF_SIZE];
    let mut size: u64 = 0;

    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        hasher.update(&buf[..n]);
        size += n as u64;
    }

    Ok(ArchiveFileMeta {
        rel_path: rel_path.to_string(),
        size,
        crc32: hasher.finalize(),
    })
}

fn resolve_source_path(source: &str, base_dir: &Path) -> PathBuf {
    let p = Path::new(source);
    if p.is_absolute() || p.exists() {
        p.to_path_buf()
    } else {
        base_dir.join(p)
    }
}

fn compute_rel_dest(dest_dir: &str) -> String {
    let trimmed = dest_dir.trim();
    let without_app = if trimmed.len() >= 5 && trimmed[..5].eq_ignore_ascii_case("{app}") {
        &trimmed[5..]
    } else {
        trimmed
    };
    without_app
        .trim_matches(['\\', '/'])
        .replace('\\', "/")
        .trim_matches('/')
        .to_string()
}

fn join_archive_rel(prefix: &str, suffix: &str) -> String {
    let clean_suffix = suffix.replace('\\', "/").trim_start_matches('/').to_string();
    if prefix.is_empty() {
        clean_suffix
    } else if clean_suffix.is_empty() {
        prefix.to_string()
    } else {
        format!("{}/{}", prefix.trim_end_matches('/'), clean_suffix)
    }
}

fn path_to_slash_string(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn is_safe_uninstall_registry_subkey(subkey: &str) -> bool {
    let norm = subkey.trim().replace('/', "\\");
    let prefix = "software\\microsoft\\windows\\currentversion\\uninstall\\";
    if norm.len() <= prefix.len() || !norm[..prefix.len()].eq_ignore_ascii_case(prefix) { return false; }
    let leaf = norm[prefix.len()..].trim_end_matches('\\');
    !leaf.is_empty() && !leaf.contains('\\') && leaf != "." && leaf != ".."
}

pub fn sanitize_relative_path(rel: &str) -> Result<PathBuf> {
    let mut out = PathBuf::new();
    for seg in rel.split(['/', '\\']) {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." || seg.contains(':') {
            bail!("Unsafe archive entry path: {}", rel);
        }
        out.push(seg);
    }
    if out.as_os_str().is_empty() {
        bail!("Empty archive entry path: {}", rel);
    }
    Ok(out)
}
