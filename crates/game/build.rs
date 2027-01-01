//! Lists the sound files, so that one more take of a sound only needs one more file, and those of
//! the surroundings.

use std::{env, fs, path::Path};

fn main() {
    let root = env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
    println!("cargo::rerun-if-changed=build.rs");
    let assets = Path::new(&root).join("assets");
    let code = list("FILES", &assets.join("sounds")) + &list("LOOPS", &assets.join("ambience"));
    let out = env::var("OUT_DIR").expect("cargo sets it");
    fs::write(Path::new(&out).join("sounds.rs"), code).expect("OUT_DIR can be written to");
}

/// Code for a list of the sound files in a folder, by name.
fn list(name: &str, folder: &Path) -> String {
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut files: Vec<_> = fs::read_dir(folder)
        .expect("the folders with sounds exist")
        .map(|entry| entry.expect("the folder can be read").path())
        .filter(|path| {
            let extension = path.extension().and_then(|e| e.to_str());
            matches!(extension, Some("ogg" | "wav"))
        })
        .collect();
    files.sort();
    let mut code = format!("pub static {name}: &[(&str, &[u8])] = &[\n");
    for path in &files {
        let name = path.file_stem().expect("a file has a name");
        code += &format!("    ({name:?}, include_bytes!({path:?})),\n");
    }
    code + "];\n"
}
