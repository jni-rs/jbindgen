//! Check that Android bindings have a stable order, using a minimal fake SDK.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const CLASSES: [&str; 8] = [
    "Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel",
];

fn write_jar(path: &Path, entries: &[(String, Vec<u8>)]) {
    let mut jar = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (name, bytes) in entries {
        jar.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        jar.write_all(bytes).unwrap();
    }
    jar.finish().unwrap();
}

fn sdk() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("order-sdk");
    let platform = root.join("platforms/android-35");
    fs::create_dir_all(&platform).unwrap();

    let mut java = String::from("package example;\n");
    for class in CLASSES.iter().rev() {
        java.push_str(&format!("class {class} {{ public void run() {{}} }}\n"));
    }
    let source = root.join("Classes.java");
    fs::write(&source, &java).unwrap();
    let classes: Vec<_> = javac::Build::new()
        .file(&source)
        .output_dir(&root)
        .compile()
        .into_iter()
        .map(|class| {
            let name = class.file_name().unwrap().to_str().unwrap();
            (format!("example/{name}"), fs::read(&class).unwrap())
        })
        .collect();

    write_jar(&platform.join("android.jar"), &classes);
    write_jar(
        &platform.join("android-stubs-src.jar"),
        &[("example/Classes.java".to_string(), java.into_bytes())],
    );
    root
}

#[test]
fn classes_are_generated_in_name_order() {
    let root = sdk();
    let status = Command::new(env!("CARGO_BIN_EXE_jbindgen"))
        .current_dir(&root)
        .env("ANDROID_HOME", &root)
        .args(["android", "--api-level", "35", "--output-dir", "out"])
        .args(
            CLASSES
                .iter()
                .flat_map(|class| ["--pattern".to_string(), format!("example.{class}")]),
        )
        .status()
        .unwrap();
    assert!(status.success());

    let module = fs::read_to_string(root.join("out/example/mod.rs")).unwrap();
    let declarations: Vec<_> = module
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub ")?.split_once(" => "))
        .map(|(name, _)| name)
        .collect();
    assert_eq!(declarations, CLASSES);

    let init_calls: Vec<_> = module
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("let _ = ")?
                .split_once("API::get(")
        })
        .map(|(name, _)| name)
        .collect();
    assert_eq!(init_calls, CLASSES);
}
