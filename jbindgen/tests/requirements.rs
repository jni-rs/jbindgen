use jbindgen::Builder;
use std::path::PathBuf;

#[test]
fn explicit_guards_preserve_signatures_and_guard_bulk_initialization() {
    let output = Builder::new()
        .input_sources(
            vec![PathBuf::from("tests/java/AnnotationTest.java")],
            vec![PathBuf::from("../annotations/src/main/java")],
            vec!["com.example.test.AnnotationTest".into()],
        )
        .requires("Lcom/example/test/AnnotationTest;", "crate::enabled()")
        .requires("Lcom/example/test/AnnotationTest;-><init>()V", "false")
        .generate()
        .unwrap();
    let text = output.to_string();
    assert!(text.contains("#[jni(requires = \"crate::enabled()\")]"));
    assert!(text.contains("#[jni(requires = \"false\")]"));
    assert!(text.contains("if CustomAnnotatedClassAPI::is_available()"));
}

#[test]
#[ignore = "requires SDK platform 36"]
fn gatt_and_clock() {
    let output = Builder::new()
        .input_android_sdk(
            36,
            vec![
                "android.bluetooth.BluetoothGatt".into(),
                "android.os.SystemClock".into(),
                "android.nfc.tech.NfcA".into(),
            ],
        )
        .android_api_check("crate::available")
        .generate()
        .unwrap();
    let text = output.to_string();
    let code = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("///") && !line.starts_with("#[allow"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(code.contains("#[jni(requires = \"crate::available(0, 18, 0)\")]\npub BluetoothGatt"));
    assert!(
        code.contains(
            "#[jni(requires = \"crate::available(0, 33, 0)\")]\nfn write_characteristic3"
        )
    );
    assert!(code.contains("#[deprecated]\nfn write_characteristic {"));
    assert!(code.contains(
        "#[jni(requires = \"crate::available(0, 35, 0)\")]\nstatic GATT_CONNECTION_TIMEOUT"
    ));
    assert!(
        code.contains("#[jni(requires = \"crate::available(0, 35, 0)\")]\nstatic fn uptime_nanos")
    );
    assert!(code.contains("if BluetoothGattAPI::is_available()"));
    assert!(code.contains("fn get_connected_devices()"));
    assert!(!code.contains("fn refresh("));

    // The platform 36 XML lacks the NfcA -> TagTechnology edge. The
    // interface is also outside the requested binding patterns.
    let nfc = code
        .split_once("pub NfcA =>")
        .unwrap()
        .1
        .split("bind_java_type!")
        .next()
        .unwrap();
    assert!(nfc.contains("fn connect()"));
    assert!(nfc.contains("fn close()"));
}

#[test]
fn versioning_requires_android_input() {
    let bad = Builder::new()
        .input_class("unused.class")
        .android_api_check("crate::check")
        .generate();
    assert!(matches!(bad, Err(jbindgen::Error::AndroidSdk(_))));
    let bad = Builder::new()
        .input_class("unused.class")
        .android_api_versions("unused.xml")
        .generate();
    assert!(matches!(bad, Err(jbindgen::Error::AndroidSdk(_))));
}
