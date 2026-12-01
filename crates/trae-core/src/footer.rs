use anyhow::{bail, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub const MAGIC_INSTALLER: [u8; 8] = *b"TRAESET3";
pub const MAGIC_UNINSTALLER: [u8; 8] = *b"TRAEUNI3";
pub const FOOTER_SIZE: usize = 32;

/// Fixed 32-byte footer located at EOF (or immediately preceding the Authenticode
/// PE Security Directory table if the executable is digitally signed) for O(1)
/// payload discovery without scanning the executable.
///
/// Layout (little-endian):
/// - [0..8]   config_offset: u64
/// - [8..16]  config_size:   u64
/// - [16..24] archive_size:  u64
/// - [24..32] magic:         [u8; 8] ("TRAESET3" or "TRAEUNI3")
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackageFooter {
    pub config_offset: u64,
    pub config_size: u64,
    pub archive_size: u64,
    pub magic: [u8; 8],
}

impl PackageFooter {
    pub fn new(config_offset: u64, config_size: u64, archive_size: u64, magic: [u8; 8]) -> Self {
        Self {
            config_offset,
            config_size,
            archive_size,
            magic,
        }
    }

    pub fn archive_offset(&self) -> u64 {
        self.config_offset.saturating_add(self.config_size)
    }

    pub fn is_installer(&self) -> bool {
        self.magic == MAGIC_INSTALLER
    }

    pub fn is_uninstaller(&self) -> bool {
        self.magic == MAGIC_UNINSTALLER
    }

    pub fn to_bytes(&self) -> [u8; FOOTER_SIZE] {
        let mut buf = [0u8; FOOTER_SIZE];
        buf[0..8].copy_from_slice(&self.config_offset.to_le_bytes());
        buf[8..16].copy_from_slice(&self.config_size.to_le_bytes());
        buf[16..24].copy_from_slice(&self.archive_size.to_le_bytes());
        buf[24..32].copy_from_slice(&self.magic);
        buf
    }

    pub fn from_bytes(buf: &[u8; FOOTER_SIZE]) -> Option<Self> {
        let mut magic = [0u8; 8];
        magic.copy_from_slice(&buf[24..32]);
        if magic != MAGIC_INSTALLER && magic != MAGIC_UNINSTALLER {
            return None;
        }
        let config_offset = u64::from_le_bytes(buf[0..8].try_into().ok()?);
        let config_size = u64::from_le_bytes(buf[8..16].try_into().ok()?);
        let archive_size = u64::from_le_bytes(buf[16..24].try_into().ok()?);
        Some(Self {
            config_offset,
            config_size,
            archive_size,
            magic,
        })
    }

    pub fn read_from_file(file: &mut File) -> Result<Option<Self>> {
        let file_len = file.metadata()?.len();
        if file_len < FOOTER_SIZE as u64 {
            return Ok(None);
        }

        // Fast path: unsigned executable with footer at exact EOF
        if let Some(footer) = Self::try_read_ending_at(file, file_len)? {
            return Ok(Some(footer));
        }

        // Authenticode-signed path: Windows signtool appends WIN_CERTIFICATE table after
        // the PE overlay and stores its file offset/size in DataDirectory[4].
        if let Some((sec_offset, sec_size)) = read_pe_security_directory(file, file_len)? {
            if sec_size > 0
                && sec_offset >= FOOTER_SIZE as u64
                && sec_offset.saturating_add(sec_size) <= file_len
            {
                if let Some(footer) = Self::try_read_ending_at(file, sec_offset)? {
                    return Ok(Some(footer));
                }
            }
        }

        Ok(None)
    }

    fn try_read_ending_at(file: &mut File, end_offset: u64) -> Result<Option<Self>> {
        if end_offset < FOOTER_SIZE as u64 {
            return Ok(None);
        }
        file.seek(SeekFrom::Start(end_offset - FOOTER_SIZE as u64))?;
        let mut buf = [0u8; FOOTER_SIZE];
        file.read_exact(&mut buf)?;

        let Some(footer) = Self::from_bytes(&buf) else {
            return Ok(None);
        };

        let expected_end = footer
            .config_offset
            .checked_add(footer.config_size)
            .and_then(|v| v.checked_add(footer.archive_size))
            .and_then(|v| v.checked_add(FOOTER_SIZE as u64));

        if expected_end != Some(end_offset) {
            bail!(
                "Package footer bounds mismatch: expected end offset {:?}, actual {}",
                expected_end,
                end_offset
            );
        }

        Ok(Some(footer))
    }
}

/// Inspects the PE Optional Header for `DataDirectory[IMAGE_DIRECTORY_ENTRY_SECURITY]`
/// (index 4). Returns `Some((file_offset, size))` if present.
fn read_pe_security_directory(file: &mut File, file_len: u64) -> Result<Option<(u64, u64)>> {
    if file_len < 0x40 {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(0))?;
    let mut dos = [0u8; 0x40];
    file.read_exact(&mut dos)?;
    if &dos[0..2] != b"MZ" {
        return Ok(None);
    }
    let e_lfanew = u32::from_le_bytes(dos[0x3C..0x40].try_into().unwrap()) as u64;
    if e_lfanew.saturating_add(24 + 152) > file_len {
        return Ok(None);
    }

    file.seek(SeekFrom::Start(e_lfanew))?;
    let mut pe_sig = [0u8; 4];
    file.read_exact(&mut pe_sig)?;
    if &pe_sig != b"PE\0\0" {
        return Ok(None);
    }

    let opt_start = e_lfanew + 24;
    file.seek(SeekFrom::Start(opt_start))?;
    let mut magic_buf = [0u8; 2];
    file.read_exact(&mut magic_buf)?;
    let opt_magic = u16::from_le_bytes(magic_buf);

    let (num_rva_off, sec_dir_off) = match opt_magic {
        0x10B => (opt_start + 92, opt_start + 128),  // PE32
        0x20B => (opt_start + 108, opt_start + 144), // PE32+
        _ => return Ok(None),
    };

    if sec_dir_off + 8 > file_len {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(num_rva_off))?;
    let mut rva_cnt_buf = [0u8; 4];
    file.read_exact(&mut rva_cnt_buf)?;
    let num_rva = u32::from_le_bytes(rva_cnt_buf);
    if num_rva <= 4 {
        return Ok(None);
    }

    file.seek(SeekFrom::Start(sec_dir_off))?;
    let mut dir_buf = [0u8; 8];
    file.read_exact(&mut dir_buf)?;
    let sec_offset = u32::from_le_bytes(dir_buf[0..4].try_into().unwrap()) as u64;
    let sec_size = u32::from_le_bytes(dir_buf[4..8].try_into().unwrap()) as u64;
    Ok(Some((sec_offset, sec_size)))
}

/// Reads only the PE stub portion (0..config_offset) if the file already contains a footer,
/// or the entire file if it is a clean stub executable.
pub fn extract_pure_stub_bytes(exe_path: &Path) -> Result<Vec<u8>> {
    let mut file = File::open(exe_path)?;
    let total_len = file.metadata()?.len();
    let stub_len = match PackageFooter::read_from_file(&mut file)? {
        Some(footer) => footer.config_offset,
        None => total_len,
    };

    file.seek(SeekFrom::Start(0))?;
    let mut stub_bytes = vec![0u8; usize::try_from(stub_len)?];
    file.read_exact(&mut stub_bytes)?;
    Ok(stub_bytes)
}
