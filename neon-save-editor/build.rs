/// Every file under `dir`, as (name with forward slashes relative to `root`, full path).
fn collect(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, std::path::PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            let name = rel.to_string_lossy().replace('\\', "/");
            // The list of picture file names is a note for people, not something the program reads.
            // map_regions.txt comes from Save Garage (GPL v3), which a closed binary cannot carry:
            // it is never built in. Someone who wants those cells can put the file in an `assets`
            // folder next to the program themselves.
            // Only artwork and its credits are built in. Anything else in the folder (game data
            // archives, for instance) is never part of the program.
            let artwork = matches!(path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(), Some("png" | "jpg" | "jpeg" | "svg" | "txt"));
            if artwork && !name.ends_with("_file names.txt") && name != "map_regions.txt" {
                out.push((name, path));
            }
        }
    }
}

/// Builds the artwork folder next to the project (../assets) into the exe: writes a table of
/// (name, bytes) that src/assets.rs includes.
fn embed_assets() {
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.join("..").join("assets");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    collect(&root, &root, &mut files);
    files.sort();
    let mut code = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for (name, path) in &files {
        println!("cargo:rerun-if-changed={}", path.display());
        code += &format!("    ({name:?}, include_bytes!({:?})),\n", path.canonicalize().unwrap_or(path.clone()).to_string_lossy());
    }
    code += "];\n";
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("embedded.rs");
    std::fs::write(out, code).expect("write embedded.rs");
}

// Embeds the artwork and the program icon in the exe.
fn main() {
    embed_assets();
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    // Deliberate, author-free version-resource strings. Leaving these unset lets
    // winresource fall back to the crate name and empty vendor fields; we set them
    // explicitly so nothing ties the binary to a person or machine.
    res.set("ProductName", "NeonTide");
    res.set("FileDescription", "NeonTide Save Editor");
    res.set("OriginalFilename", "NeonTide.exe");
    res.set("InternalName", "NeonTide");
    res.set("CompanyName", "NeonTide");
    res.set("LegalCopyright", "");
    // The GNU toolchain needs windres and ar; on this PC they come with WinLibs.
    let winlibs = std::env::var("LOCALAPPDATA")
        .map(|l| std::path::PathBuf::from(l).join("Microsoft/WinGet/Packages/BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe/mingw64/bin"));
    if let Ok(bin) = winlibs {
        if bin.join("windres.exe").is_file() {
            res.set_windres_path(&bin.join("windres.exe").to_string_lossy());
            res.set_ar_path(&bin.join("ar.exe").to_string_lossy());
        }
    }
    if let Err(e) = res.compile() {
        println!("cargo:warning=could not embed the icon: {e}");
    }
}
