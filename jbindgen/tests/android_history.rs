//! Exercise Android metadata selection without requiring an installed Android SDK.
//! Each CLI invocation gets its own ANDROID_HOME without changing the test process.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

fn sdk() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("history-sdk");
    let platform = root.join("platforms/android-35");
    fs::create_dir_all(platform.join("data")).unwrap();
    let java = r#"package example;
        interface Parent { void inherited(); }
        public class Child implements Parent {
            public static final int FLAG = 1;
            public void inherited() {}
            public void recent() {}
            public void removed() {}
            public void future() {}
            public void unresolved() {}
        }
        class Unlisted { public void example() {} }
    "#;
    let source = root.join("Child.java");
    fs::write(&source, java).unwrap();
    let classes = javac::Build::new()
        .file(&source)
        .output_dir(&root)
        .compile();
    let mut src =
        zip::ZipWriter::new(fs::File::create(platform.join("android-stubs-src.jar")).unwrap());
    src.start_file(
        "example/Child.java",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    src.write_all(java.as_bytes()).unwrap();
    src.finish().unwrap();
    let mut jar = zip::ZipWriter::new(fs::File::create(platform.join("android.jar")).unwrap());
    for class in classes {
        jar.start_file(
            format!("example/{}", class.file_name().unwrap().to_str().unwrap()),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        jar.write_all(&fs::read(class).unwrap()).unwrap();
    }
    jar.finish().unwrap();
    root
}

const HISTORY: &str = r#"<api version="3">
    <class name="example/Child" since="20">
        <method name="recent()V" since="32"/>
        <method name="removed()V" removed="35"/>
        <method name="future()V" since="36"/>
        <field name="FLAG" since="36" sdks="30:5,0:36"/>
    </class>
    <class name="example/Parent" since="10">
        <method name="&lt;init>()V"/>
        <method name="inherited()V" since="21"/>
    </class>
</api>"#;

fn android(root: &Path, args: &[&str], success: bool) -> (String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_jbindgen"))
        .current_dir(root)
        .env("ANDROID_HOME", root)
        .env("RUST_LOG", "jbindgen=warn")
        .args([
            "android",
            "--api-level",
            "35",
            "--pattern",
            "example.Child",
            "--pattern",
            "example.Unlisted",
        ])
        .args(args)
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.success(), success, "{args:?}: {stderr}");
    (String::from_utf8(output.stdout).unwrap(), stderr)
}

#[test]
fn history_and_runtime_checks_are_independent() {
    let root = sdk();
    let platform_history = root.join("platforms/android-35/data/api-versions.xml");
    if platform_history.exists() {
        fs::remove_file(&platform_history).unwrap();
    }
    let check = ["--api-check", "crate::available"];
    let (plain, _) = android(&root, &[], true);
    assert!(plain.contains("fn removed("));
    assert!(!plain.contains("#[jni(requires"));
    assert!(android(&root, &check, false).1.contains("api-versions.xml"));
    assert!(
        android(&root, &["--api-versions", "missing.xml"], false)
            .1
            .contains("missing.xml")
    );

    fs::write(&platform_history, "<api version=\"unknown\"/>").unwrap();
    assert!(
        android(&root, &[], true)
            .1
            .contains("using the SDK stubs alone")
    );
    assert!(android(&root, &check, false).1.contains("api-versions.xml"));
    assert!(
        android(
            &root,
            &["--api-versions", platform_history.to_str().unwrap()],
            false
        )
        .1
        .contains("api-versions.xml")
    );

    fs::write(&platform_history, HISTORY).unwrap();
    let (filtered, warnings) = android(&root, &[], true);
    assert!(!filtered.contains("fn removed("));
    assert!(!filtered.contains("fn future("));
    assert!(filtered.contains("static FLAG"));
    assert!(filtered.contains("fn recent("));
    assert!(filtered.contains("fn unresolved("));
    assert!(filtered.contains("pub Unlisted"));
    assert!(warnings.contains("Lexample/Child;->unresolved()V"));
    assert!(!filtered.contains("#[jni(requires"));

    // An explicit override also works without a callback.
    fs::write(
        root.join("override.xml"),
        HISTORY.replace("removed=\"35\"", "removed=\"36\""),
    )
    .unwrap();
    let (custom, _) = android(&root, &["--api-versions", "override.xml"], true);
    assert!(custom.contains("fn removed("));
    assert!(!custom.contains("#[jni(requires"));

    let (checked, warnings) = android(&root, &check, true);
    assert!(checked.contains("crate::available(0, 20, 0)"));
    assert!(checked.contains("crate::available(0, 32, 0)"));
    assert!(checked.contains("crate::available(30, 5, 0)"));
    // The interface is known from the stubs but has no dated XML edge.
    assert!(checked.contains("crate::available(0, 35, 0)"));
    assert!(checked.contains("fn inherited("));
    assert!(!checked.contains("fn removed("));
    assert!(!checked.contains("fn future("));
    assert!(!checked.contains("fn new("));
    assert!(!checked.contains("fn unresolved("));
    assert!(!checked.contains("pub Unlisted"));
    assert!(warnings.contains("Lexample/Child;->unresolved()V"));

    fs::write(
        root.join("flags.csv"),
        "Lexample/Child;->recent()V,public-api\nLexample/Child;->removed()V,sdk\n",
    )
    .unwrap();
    let (csv, _) = android(&root, &["--hiddenapi-flags", "flags.csv"], true);
    assert!(csv.contains("fn recent("));
    assert!(!csv.contains("fn inherited("));
    assert!(!csv.contains("fn removed("));
}
