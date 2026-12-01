use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use trae_core::{
    expand_constants, extract_solid_archive, read_installer_payload, InstallerBuilder, IssParser,
};

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "forgepack_{}_{}_{}",
        prefix,
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn test_iss_parser_comprehensive_sections_and_constants() {
    let iss = "\u{feff};\
               \n; Comment line\r\n\
               // Slash comment\r\n\
               [Setup]\r\n\
               AppName=Forge;Pack Demo\r\n\
               AppVersion=3.0.1\r\n\
               AppPublisher=ForgePack\r\n\
               AppPublisherURL=https://github.com/yangdw2024/ForgePack\r\n\
               DefaultDirName={autopf}\\ForgeDemo\r\n\
               DefaultGroupName=ForgeDemo\r\n\
               Compression=zlib\r\n\
               OutputDir=out_pkg\r\n\
               OutputBaseFilename=ForgeDemoSetup\r\n\
               PrivilegesRequired=lowest\r\n\
               LicenseText=Line A; semi\\nLine B\r\n\
               \r\n\
               [Files]\r\n\
               Source: \"bin\\app;v1.exe\"; DestDir: \"{app}\\bin\"; DestName: \"app.exe\"; Flags: ignoreversion\r\n\
               Source: \"docs\\readme.txt\"; DestDir: \"{app}\"\r\n\
               \r\n\
               [Icons]\r\n\
               Name: \"{group}\\ForgeDemo\"; Filename: \"{app}\\bin\\app.exe\"; Parameters: \"--flag=1\"; WorkingDir: \"{app}\\bin\"\r\n\
               Name: \"{autodesktop}\\ForgeDemo\"; Filename: \"{app}\\bin\\app.exe\"\r\n\
               \r\n\
               [Registry]\r\n\
               Root: HKCU; Subkey: \"Software\\ForgeDemo\"; ValueType: string; ValueName: \"InstallPath\"; ValueData: \"{app}\"\r\n\
               \r\n\
               [Run]\r\n\
               Filename: \"{app}\\bin\\app.exe\"; Parameters: \"--post-install\"; Flags: nowait\r\n";

    let parsed = IssParser::parse_str(iss).expect("parse comprehensive .iss");
    assert_eq!(parsed.setup.app_name, "Forge;Pack Demo");
    assert_eq!(parsed.setup.app_version, "3.0.1");
    assert_eq!(parsed.setup.output_base_filename, "ForgeDemoSetup");
    assert_eq!(parsed.setup.license_text, "Line A; semi\nLine B");
    assert_eq!(parsed.files.len(), 2);
    assert_eq!(parsed.files[0].source, "bin\\app;v1.exe");
    assert_eq!(parsed.files[0].dest_dir, "{app}\\bin");
    assert_eq!(parsed.files[0].dest_name, "app.exe");
    assert_eq!(parsed.files[0].flags, "ignoreversion");
    assert_eq!(parsed.icons.len(), 2);
    assert_eq!(parsed.icons[0].parameters, "--flag=1");
    assert_eq!(parsed.registry.len(), 1);
    assert_eq!(parsed.registry[0].subkey, "Software\\ForgeDemo");
    assert_eq!(parsed.run.len(), 1);
    assert_eq!(parsed.run[0].flags, "nowait");

    // Round-trip serialization check
    let regenerated = parsed.to_iss_string();
    let reparsed = IssParser::parse_str(&regenerated).expect("reparse regenerated .iss");
    assert_eq!(reparsed, parsed);

    // Constant expansion check
    let expanded_app = expand_constants("{app}\\bin\\app.exe", Some(r"D:\Apps\Demo\"), "ForgeDemo");
    assert_eq!(expanded_app, r"D:\Apps\Demo\bin\app.exe");
    let expanded_pf = expand_constants("{AUTOPF}\\ForgeDemo", None, "ForgeDemo");
    assert!(!expanded_pf.to_ascii_lowercase().contains("{autopf}"));
}

#[test]
fn test_core_archive_and_footer_streaming_round_trip() {
    let work = unique_temp_dir("core_rt");
    let src_dir = work.join("payload_src");
    fs::create_dir_all(src_dir.join("nested")).unwrap();
    fs::write(src_dir.join("main.bin"), vec![0xABu8; 64 * 1024 + 77]).unwrap();
    fs::write(src_dir.join("nested").join("cfg.ini"), b"[app]\nmode=prod\n").unwrap();

    let iss_path = work.join("demo.iss");
    let iss_content = format!(
        "[Setup]\nAppName=StreamCheck\nAppVersion=1.2\nOutputDir=dist_out\nOutputBaseFilename=StreamSetup\n\n[Files]\nSource: \"{}\"; DestDir: \"{{app}}\"\n",
        src_dir.display()
    );
    fs::write(&iss_path, iss_content).unwrap();

    let fake_stub = work.join("stub.exe");
    fs::write(&fake_stub, b"MZ_STUB_HEADER_BYTES").unwrap();

    let script = IssParser::parse_file(&iss_path).unwrap();
    let report = InstallerBuilder::build(&script, &work, None, Some(&fake_stub)).unwrap();
    assert_eq!(report.file_count, 2);
    assert!(report.output_path.ends_with("StreamSetup.exe"));

    let (footer, cfg) = read_installer_payload(&report.output_path).unwrap();
    let mut f = File::open(&report.output_path).unwrap();
    std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(footer.archive_offset())).unwrap();
    let limited = f.take(footer.archive_size);
    let extract_dir = work.join("extracted");
    let installed = extract_solid_archive(limited, &cfg.files_meta, &extract_dir, |_, _, _| {}).unwrap();
    assert_eq!(installed.len(), 2);
    assert_eq!(
        fs::read(extract_dir.join("main.bin")).unwrap(),
        vec![0xABu8; 64 * 1024 + 77]
    );
    assert_eq!(
        fs::read(extract_dir.join("nested").join("cfg.ini")).unwrap(),
        b"[app]\nmode=prod\n"
    );

    let _ = fs::remove_dir_all(&work);
}

#[cfg(windows)]
fn locate_real_forge_stub() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("FORGE_STUB_EXE") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .parent()?;
    for profile in ["release", "debug"] {
        for name in ["forge-stub.exe", "trae-stub.exe"] {
            let candidate = workspace_root.join("target").join(profile).join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(windows)]
#[test]
fn test_win32_stub_e2e_build_silent_install_and_uninstall() {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let Some(stub_exe) = locate_real_forge_stub() else {
        eprintln!("Skipping Win32 stub binary E2E test: forge-stub.exe not built yet.");
        return;
    };

    let work = unique_temp_dir("win32_e2e");
    let src_dir = work.join("app_files");
    fs::create_dir_all(src_dir.join("sub")).unwrap();
    fs::write(src_dir.join("hello.txt"), b"ForgePack E2E payload line\n").unwrap();
    fs::write(src_dir.join("sub").join("data.json"), br#"{"ok":true}"#).unwrap();

    let unique_app = format!("ForgePackE2ERegression_{}", std::process::id());
    let iss_text = format!(
        "[Setup]\n\
         AppName={app}\n\
         AppVersion=3.0.1\n\
         AppPublisher=ForgePack CI\n\
         DefaultDirName={{localappdata}}\\{app}\n\
         OutputDir=out\n\
         OutputBaseFilename=E2ESetup\n\
         LicenseText=E2E Test License\\nLine 2\n\n\
         [Files]\n\
         Source: \"app_files\"; DestDir: \"{{app}}\"\n",
        app = unique_app
    );
    let iss_path = work.join("e2e.iss");
    fs::write(&iss_path, iss_text).unwrap();

    let script = IssParser::parse_file(&iss_path).unwrap();
    let report = InstallerBuilder::build(&script, &work, None, Some(&stub_exe)).unwrap();
    assert!(report.output_path.is_file());
    assert_eq!(report.file_count, 2);

    let install_dir = work.join("installed_target");
    let dir_arg = format!("/DIR=\"{}\"", install_dir.display());
    let status = Command::new(&report.output_path)
        .arg("/SILENT")
        .arg(&dir_arg)
        .status()
        .expect("run single-file setup.exe");
    assert!(status.success(), "silent install failed: {:?}", status);

    assert_eq!(
        fs::read(install_dir.join("hello.txt")).unwrap(),
        b"ForgePack E2E payload line\n"
    );
    assert_eq!(
        fs::read(install_dir.join("sub").join("data.json")).unwrap(),
        br#"{"ok":true}"#
    );
    let unins_exe = install_dir.join("unins000.exe");
    assert!(unins_exe.is_file(), "unins000.exe must be generated");

    let reg_subkey = format!(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}",
        unique_app
    );
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    {
        let key = hkcu
            .open_subkey(&reg_subkey)
            .expect("uninstall registry key must exist");
        let display_name: String = key.get_value("DisplayName").unwrap();
        assert_eq!(display_name, unique_app);
    }

    let u_status = Command::new(&unins_exe)
        .arg("/SILENT")
        .status()
        .expect("run unins000.exe");
    assert!(u_status.success(), "silent uninstall failed: {:?}", u_status);

    // Stage 2 runs detached from %TEMP%; poll up to 10 seconds for full self-deletion cleanup.
    let mut cleaned = false;
    for _ in 0..100 {
        let dir_gone = !install_dir.exists();
        let reg_gone = hkcu.open_subkey(&reg_subkey).is_err();
        if dir_gone && reg_gone {
            cleaned = true;
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    assert!(
        cleaned,
        "uninstaller stage 2 did not remove install dir and registry key in time"
    );

    let _ = fs::remove_dir_all(&work);
}
