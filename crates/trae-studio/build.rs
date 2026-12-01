use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") else {
        return;
    };
    let dir = PathBuf::from(&manifest_dir);
    let manifest_path = dir.join("app.manifest");
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg=/MANIFESTINPUT:{}",
        manifest_path.display()
    );

    let assets_dir = dir.join("..").join("..").join("assets");
    let rc_path = assets_dir.join("forgepack.rc");
    let ico_path = assets_dir.join("forgepack.ico");
    println!("cargo:rerun-if-changed={}", rc_path.display());
    println!("cargo:rerun-if-changed={}", ico_path.display());

    if let Ok(out_dir) = std::env::var("OUT_DIR") {
        let out_res = PathBuf::from(out_dir).join("forgepack.res");
        if rc_path.is_file() && compile_rc(&rc_path, &out_res) {
            println!("cargo:rustc-link-arg={}", out_res.display());
            return;
        }
    }
    let precompiled = assets_dir.join("forgepack.res");
    if precompiled.is_file() {
        println!("cargo:rustc-link-arg={}", precompiled.display());
    }
}

fn compile_rc(rc_path: &PathBuf, out_res: &PathBuf) -> bool {
    if let Ok(status) = Command::new("rc.exe")
        .arg("/nologo")
        .arg("/fo")
        .arg(out_res)
        .arg(rc_path)
        .status()
    {
        if status.success() && out_res.is_file() {
            return true;
        }
    }
    if let (Ok(sdk_dir), Ok(sdk_ver)) = (
        std::env::var("WindowsSdkDir"),
        std::env::var("WindowsSDKVersion"),
    ) {
        let candidate = PathBuf::from(sdk_dir)
            .join("bin")
            .join(sdk_ver.trim_end_matches(['\\', '/']))
            .join("x64")
            .join("rc.exe");
        if candidate.is_file() {
            if let Ok(status) = Command::new(candidate)
                .arg("/nologo")
                .arg("/fo")
                .arg(out_res)
                .arg(rc_path)
                .status()
            {
                return status.success() && out_res.is_file();
            }
        }
    }
    false
}
