use std::{env, fs, path::PathBuf, process::Command};

fn resource_compiler() -> PathBuf {
    if let Some(bin) = env::var_os("RC") {
        return bin.into();
    }
    let kits = env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("ProgramFiles(x86)").expect("Windows SDK required"))
                .join("Windows Kits/10")
        });
    let host = if env::var("HOST").unwrap().starts_with("aarch64") {
        "arm64"
    } else {
        "x64"
    };
    let from_sdk = fs::read_dir(kits.join("bin"))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path().join(host).join("rc.exe"))
        .filter(|p| p.is_file())
        .max();
    from_sdk.unwrap_or_else(|| "rc.exe".into())
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    for name in [
        "assets/Calculator.ico",
        "assets/app.rc",
        "assets/app.manifest",
    ] {
        println!("cargo:rerun-if-changed={name}");
    }
    println!("cargo:rerun-if-env-changed=RC");
    let dest = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app.res");
    let status = Command::new(resource_compiler())
        .args(["/nologo", "/fo"])
        .arg(&dest)
        .arg("assets/app.rc")
        .status()
        .expect("Install the Windows SDK or set RC to rc.exe");
    assert!(status.success(), "Windows resource compilation failed");
    println!("cargo:rustc-link-arg-bin=AsmCalculator={}", dest.display());
    // Keep the MSVC support code static, but use Windows 10/11's Universal
    // CRT. The application must run without the separate VC redistributable.
    println!("cargo:rustc-link-arg=/NODEFAULTLIB:libucrt.lib");
    println!("cargo:rustc-link-arg=/DEFAULTLIB:ucrt.lib");

    println!("cargo:rustc-link-arg-bin=AsmCalculator=/Brepro");
    println!("cargo:rustc-link-arg-bin=AsmCalculator=/MANIFEST:NO");
}
