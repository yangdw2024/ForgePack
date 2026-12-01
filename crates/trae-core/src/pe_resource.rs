#[cfg(all(windows, feature = "pe-inject"))]
mod win_impl {
    use anyhow::{bail, Context, Result};
    use std::ffi::c_void;
    use std::fs;
    use std::path::Path;
    use windows_sys::Win32::System::LibraryLoader::{
        BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW,
    };

    const RT_ICON: *const u16 = 3 as *const u16;
    const RT_GROUP_ICON: *const u16 = 14 as *const u16;
    const RT_MANIFEST: *const u16 = 24 as *const u16;
    const LANG_NEUTRAL: u16 = 0;

    #[allow(clippy::manual_dangling_ptr)]
    fn make_int_resource(id: u16) -> *const u16 {
        (id as usize) as *const u16
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Injects a standard Windows `.ico` file into `exe_path` as icon group #1
    /// (`RT_GROUP_ICON` + `RT_ICON` entries), replacing the default ForgePack icon.
    pub fn inject_ico_into_pe(exe_path: &Path, ico_path: &Path) -> Result<()> {
        let ico_bytes = fs::read(ico_path)
            .with_context(|| format!("Failed to read SetupIconFile {:?}", ico_path))?;
        if ico_bytes.len() < 6 {
            bail!("Invalid .ico file (too small): {:?}", ico_path);
        }
        let reserved = u16::from_le_bytes([ico_bytes[0], ico_bytes[1]]);
        let img_type = u16::from_le_bytes([ico_bytes[2], ico_bytes[3]]);
        let count = u16::from_le_bytes([ico_bytes[4], ico_bytes[5]]) as usize;
        if reserved != 0 || img_type != 1 || count == 0 {
            bail!("Invalid .ico header in {:?}", ico_path);
        }
        if ico_bytes.len() < 6 + count * 16 {
            bail!("Truncated .ico directory in {:?}", ico_path);
        }

        // Build GRPICONDIR (6 bytes) + count * GRPICONDIRENTRY (14 bytes each)
        let mut grp_buf = Vec::with_capacity(6 + count * 14);
        grp_buf.extend_from_slice(&0u16.to_le_bytes());
        grp_buf.extend_from_slice(&1u16.to_le_bytes());
        grp_buf.extend_from_slice(&(count as u16).to_le_bytes());

        let mut icon_images: Vec<(u16, &[u8])> = Vec::with_capacity(count);
        for i in 0..count {
            let off = 6 + i * 16;
            let width = ico_bytes[off];
            let height = ico_bytes[off + 1];
            let color_count = ico_bytes[off + 2];
            let resv = ico_bytes[off + 3];
            let planes = u16::from_le_bytes([ico_bytes[off + 4], ico_bytes[off + 5]]);
            let bit_count = u16::from_le_bytes([ico_bytes[off + 6], ico_bytes[off + 7]]);
            let bytes_in_res = u32::from_le_bytes([
                ico_bytes[off + 8],
                ico_bytes[off + 9],
                ico_bytes[off + 10],
                ico_bytes[off + 11],
            ]) as usize;
            let image_offset = u32::from_le_bytes([
                ico_bytes[off + 12],
                ico_bytes[off + 13],
                ico_bytes[off + 14],
                ico_bytes[off + 15],
            ]) as usize;

            if image_offset.saturating_add(bytes_in_res) > ico_bytes.len() {
                bail!("Icon image #{} out of bounds in {:?}", i, ico_path);
            }

            let res_id = (i + 1) as u16;
            grp_buf.push(width);
            grp_buf.push(height);
            grp_buf.push(color_count);
            grp_buf.push(resv);
            grp_buf.extend_from_slice(&planes.to_le_bytes());
            grp_buf.extend_from_slice(&bit_count.to_le_bytes());
            grp_buf.extend_from_slice(&(bytes_in_res as u32).to_le_bytes());
            grp_buf.extend_from_slice(&res_id.to_le_bytes());

            icon_images.push((res_id, &ico_bytes[image_offset..image_offset + bytes_in_res]));
        }

        let w_exe = to_wide(&exe_path.to_string_lossy());
        unsafe {
            let h_update = BeginUpdateResourceW(w_exe.as_ptr(), 0);
            if h_update.is_null() {
                bail!("BeginUpdateResourceW failed for {:?}", exe_path);
            }

            for (res_id, img_slice) in &icon_images {
                let ok = UpdateResourceW(
                    h_update,
                    RT_ICON,
                    (*res_id as usize) as *const u16,
                    LANG_NEUTRAL,
                    img_slice.as_ptr() as *const c_void,
                    img_slice.len() as u32,
                );
                if ok == 0 {
                    EndUpdateResourceW(h_update, 1);
                    bail!("UpdateResourceW(RT_ICON #{}) failed", res_id);
                }
            }

            let ok_grp = UpdateResourceW(
                h_update,
                RT_GROUP_ICON,
                make_int_resource(1),
                LANG_NEUTRAL,
                grp_buf.as_ptr() as *const c_void,
                grp_buf.len() as u32,
            );
            if ok_grp == 0 {
                EndUpdateResourceW(h_update, 1);
                bail!("UpdateResourceW(RT_GROUP_ICON) failed");
            }

            if EndUpdateResourceW(h_update, 0) == 0 {
                bail!("EndUpdateResourceW failed when committing icon update");
            }
        }

        Ok(())
    }

    /// Dynamically updates the embedded Win32 Application Manifest (`RT_MANIFEST` #1)
    /// to set UAC elevation level (`requireAdministrator` vs `asInvoker`) while keeping
    /// Common Controls v6 and PerMonitorV2 DPI awareness intact.
    pub fn inject_uac_manifest_into_pe(exe_path: &Path, privileges_required: &str) -> Result<()> {
        let level = match privileges_required.trim().to_ascii_lowercase().as_str() {
            "admin" | "poweruser" | "highest" => "requireAdministrator",
            _ => "asInvoker",
        };

        let manifest_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="3.1.0.0" processorArchitecture="*" name="ForgePack.Setup" type="win32"/>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="{level}" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#
        );

        let w_exe = to_wide(&exe_path.to_string_lossy());
        let bytes = manifest_xml.as_bytes();
        unsafe {
            let h_update = BeginUpdateResourceW(w_exe.as_ptr(), 0);
            if h_update.is_null() {
                bail!("BeginUpdateResourceW failed for manifest update on {:?}", exe_path);
            }
            let ok = UpdateResourceW(
                h_update,
                RT_MANIFEST,
                make_int_resource(1),
                LANG_NEUTRAL,
                bytes.as_ptr() as *const c_void,
                bytes.len() as u32,
            );
            if ok == 0 {
                EndUpdateResourceW(h_update, 1);
                bail!("UpdateResourceW(RT_MANIFEST) failed");
            }
            if EndUpdateResourceW(h_update, 0) == 0 {
                bail!("EndUpdateResourceW failed when committing manifest update");
            }
        }
        Ok(())
    }
}

#[cfg(all(windows, feature = "pe-inject"))]
pub use win_impl::{inject_ico_into_pe, inject_uac_manifest_into_pe};

#[cfg(not(all(windows, feature = "pe-inject")))]
pub fn inject_ico_into_pe(_exe_path: &std::path::Path, _ico_path: &std::path::Path) -> anyhow::Result<()> {
    Ok(())
}

#[cfg(not(all(windows, feature = "pe-inject")))]
pub fn inject_uac_manifest_into_pe(
    _exe_path: &std::path::Path,
    _privileges_required: &str,
) -> anyhow::Result<()> {
    Ok(())
}
