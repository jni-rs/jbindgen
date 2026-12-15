# jbindgen

A library and CLI tool for generating Rust JNI bindings by parsing Java APIs.

`jbindgen` parses Java source code or bytecode and generates safe Rust JNI bindings compatible with
the `jni` crate.

## Features

- Parse `.java` source files
  - Uses an embedded Java compiler, based on `javax.tools.JavaCompiler` API (not shelling out to
    `javac`)
  - Supports parsing source code within a .jar file (such as Android SDK source stubs)
  - Supports `@Deprecated` annotations
  - Supports `@RustName` annotation for overriding generated Rust names from Java source code
  - Supports `@RustPrimitive` parameter annotation for specifying custom Rust primitive type mappings
    (e.g. newtype wrappers around `long` for boxed native handles)
  - Supports extracting Javadoc comments for documentation
- Parse `.class` files and `.jar` files containing compiled bytecode
  - Uses the `cafebabe` crate for parsing Java class files
  - Skips `package-info.class` and `module-info.class`, which describe packages
    and modules
- Android SDK bindings support
  - Matches compiled and source stubs and automatically consults Metalava's
    `api-versions.xml` history when available.
  - Optionally generates [runtime version checks](#android-sdk-level-checks)
    for Android platform levels and SDK extensions before JNI lookups.
  - Supports [additional filtering](#optional-hidden-api-filtering) with
    `hiddenapi-flags.csv`.
- Generates `jni::bind_java_type!` based JNI bindings
  - Supports constructors, methods, native methods and fields
  - Uses declared Java names independently of filenames. A file called
    `class.java` can contain a package-private class with a different name.
    Rust keywords in package and type names get a trailing underscore, so
    `example.type.match` becomes `example::type_::match_` in Rust.
  - Supports calling and/or implementing native methods (generates safe trait for implementation of
    native methods)
  - Supports casting to superclasses and interfaces
  - Supports static and instance methods/fields
  - Fields that are `final` in Java are generated as read-only in Rust
  - Uses raw identifiers for Rust keywords in member names (e.g. `r#match`, `r#type`).
    Keywords that cannot be raw identifiers get a trailing underscore (e.g. `self_`).
  - Keeps method names and appends underscores to conflicting field accessors.
    For example, if a class has both a field `foo` and a method `setFoo`, the
    field setter becomes `set_foo_` and the method remains `set_foo`.
  - Automatically gives overloaded methods unique Rust names by appending arity and parameter-type
    suffixes
  - Warns about non-overloaded methods that clash (e.g. `toUri` vs `toURI` both want to map to
    `to_uri`)
  - Explicitly skip specific methods/fields
  - Override the default method / field names in Rust
- Supports linking with existing bindings by providing your own list of Rust -> Java type mappings
- Generates `jni_init` functions for each module to pre-load and cache class references and
  method/field IDs and register native method implementations
  - Lets you explicitly control when bindings are initialized at runtime (alternative to lazy
    initialization)
  - Lets you specify a custom `ClassLoader` for loading classes
  - Enables runtime testing of binding correctness (since it will error if any class/method/field is
    missing or has an incorrect signature)
- API for integration into build scripts or other tools
  - `Builder` API for configuring binding generation options programmatically
  - `Bindings` output that gives control over how to write the generated bindings
    - Generate a single file with all bindings
    - Generate a module tree (based on the Java package hierarchy) with one file per class
- `jbindgen` CLI tool enables you to generate bindings ahead of time, instead of at build time

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
jbindgen = "0.1.0"
```

Or install the CLI tool:

```bash
cargo install jbindgen
```

## Library Usage

```rust
//! An example build script that generates JNI bindings using jbindgen.
use jbindgen::Builder;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = std::env::var("OUT_DIR")?;
    let bindings_path = PathBuf::from(out_dir).join("bindings.rs");

    let bindings = Builder::new()
        .input_class("src/java/com/example/MyClass.class")
        .generate()?;

    bindings.write_to_file(&bindings_path)?;

    // In your lib.rs or main.rs, include the generated bindings:
    // include!(concat!(env!("OUT_DIR"), "/bindings.rs"));

    Ok(())
}
```

## CLI Usage

Basic usage:

```bash
# Generate bindings to stdout (assuming bindings will be imported under `crate` root in lib.rs or main.rs)
jbindgen classfile MyClass.class

# Write bindings to a file
jbindgen classfile -o bindings.rs MyClass.class

# Specify a custom root module path
jbindgen classfile --root crate::bindings MyClass.class

# Use a custom Rust type name
jbindgen classfile --rust-name MyCustomType MyClass.class

# Generate a private type
jbindgen classfile --private MyClass.class
```

### JAR Files

Generate bindings for all classes in a JAR:

```bash
# Output to stdout (all classes concatenated)
jbindgen classfile mylib.jar

# Filter by package prefix
jbindgen classfile --pattern com.example mylib.jar

# Write each class to a separate file in a directory
jbindgen classfile --output-dir bindings/ mylib.jar
```

### Java Source Files

Generate bindings from Java source files:

```bash
# Generate bindings for a specific Java source file (assuming bindings will be imported under `crate` root in lib.rs or main.rs)
jbindgen java MyClass.java

# Specify a custom root module path
jbindgen java --root crate::bindings::jni src/MyClass.java
```

### Android SDK Bindings

Set `ANDROID_HOME` or `ANDROID_SDK_ROOT` and install the SDK platform you
want to generate bindings from. The examples use API 36. The platform
directory supplies `android.jar`, `android-stubs-src.jar` and Metalava's
public API history in `data/api-versions.xml`.

For an app that supports older devices, define
[`sdk_at_least` in your crate root](#define-the-check-in-your-app) and pass
its path to `--api-check`. This generates runtime checks before JNI lookups.
Use `jni` 0.22.5 or later for these bindings.

```bash
# Include the generated file with include!("sdk.rs") in src/lib.rs.
jbindgen android --api-level 36 \
    --pattern android.bluetooth.BluetoothGatt --pattern android.os.SystemClock \
    --api-check crate::sdk_at_least --output-file src/sdk.rs
```

Alternatively, generate a module tree and declare `pub mod sdk;` in
`src/lib.rs`. Set `--root` to the Rust module path of the generated bindings.

```bash
jbindgen android --api-level 36 --pattern 'android.bluetooth.le.*' \
    --api-check crate::sdk_at_least --root crate::sdk --output-dir src/sdk
```

To inspect bindings without adding runtime checks, omit `--api-check`.

```bash
jbindgen android --api-level 36 --pattern android.os.Build
```

#### How jbindgen selects APIs

jbindgen starts with classes and members present in both the compiled SDK
stubs and the source stubs. It automatically reads the selected platform's
Metalava history when present. It excludes APIs that the history shows were
removed or aren't available yet, taking SDK extension alternatives into
account. To use a different history file, pass `--api-versions PATH` or
`.android_api_versions(path)` with or without a runtime checker.

- **Without a checker**, jbindgen warns and uses the stubs alone if it
  cannot load the platform history. When history is incomplete, it keeps
  and warns about unresolved declarations. JNI lookups can fail on older
  devices.
- **With a checker**, jbindgen requires the history file. It warns and skips
  unresolved declarations to avoid unguarded JNI lookups. If only the stubs
  record a parent relationship needed to resolve a member, the generated
  check requires at least the selected platform level for that relationship.

An explicitly supplied history file must exist and parse successfully.

#### Optional hidden API filtering

Use `--hiddenapi-flags PATH` or `.hiddenapi_flags(path)` if you also need
Android's release-specific `hiddenapi-flags.csv` policy. This additional
filter keeps only members whose exact DEX signatures have an allowed flag
(`public-api` or `sdk` by default). Missing signatures are excluded, which
can drop public members recorded under a different declaring class.
`--allow-unsupported` and `--max-target` relax only this filter. The CSV
cannot add declarations missing from the stubs or supply runtime checks.

### Android SDK Level Checks

If you build against SDK 36 and support older devices, some APIs will be
missing at runtime. For example, `SystemClock.uptimeNanos()` requires API
35. With runtime checks enabled on an API 34 device, the bindings skip
the lookup for `uptimeNanos()` so you can still call `uptimeMillis()`.
Calling the newer method returns `UnsupportedVersion`.

#### Define the check in your app

Add `android_system_properties` to your app's `Cargo.toml`.

```toml
[dependencies]
android_system_properties = "0.1.7"
```

Put this function in `src/lib.rs` or `src/main.rs`. It reads the device's
SDK level once, without calling back into the bindings during initialization.

```rust
fn sdk_at_least(sdk: u32, major: u32, minor: u32) -> bool {
    use android_system_properties::AndroidSystemProperties;
    use std::sync::LazyLock;

    static DEVICE: LazyLock<Option<(u32, u32)>> = LazyLock::new(|| {
        let props = AndroidSystemProperties::new();
        let major = props.get("ro.build.version.sdk")?.parse().ok()?;
        // Older Android releases only report a major version.
        let minor = props
            .get("ro.build.version.sdk_full")
            .and_then(|v| v.split_once('.')?.1.parse().ok())
            .unwrap_or(0);
        Some((major, minor))
    });

    sdk == 0 && DEVICE.is_some_and(|level| level >= (major, minor))
}
```

SDK ID `0` identifies the Android platform. For example, `sdk_at_least(0, 36, 1)`
checks for Android API 36.1 or later. Nonzero IDs identify SDK extensions,
with the required extension version in `major`. This example returns `false`
for extensions, so it only uses APIs guaranteed by the platform.

#### Generate bindings with Cargo

Add `jbindgen` to your build dependencies. In `build.rs`, use
`.android_api_check()` to name the function in your app.

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR")?);
    jbindgen::Builder::new()
        .input_android_sdk(36, vec!["android.os.SystemClock".into()])
        .android_api_check("crate::sdk_at_least")
        .generate()?
        .write_to_file(out.join("sdk.rs"))?;
    Ok(())
}
```

Include the generated file alongside `sdk_at_least` in your crate root.

```rust
include!(concat!(env!("OUT_DIR"), "/sdk.rs"));
```

### Custom Requirements

For Java sources, class files or additional application constraints,
use `.requires("Lcom/example/Feature;->run()V", "crate::enabled()")`.
A class signature such as `Lcom/example/Feature;` guards the entire type.
Repeated requirements are combined with logical AND. Expressions are
trusted Rust code.

## Example

Given a Java class:

```java
package com.example;

public class Calculator {
    public Calculator() {}

    public static int add(int a, int b) {
        return a + b;
    }

    public int square(int x) {
        return x * x;
    }
}
```

Generate bindings:

```bash
jbindgen java com/example/Calculator.java
```

Output:

```rust
// This file was generated by jbindgen. Do not edit manually.

mod com {
    mod example {
        use jni::bind_java_type;

        bind_java_type! {
            /// Test class with various method signatures.
            pub Calculator => "com.example.Calculator",
            type_map = {
                Calculator => "com.example.Calculator",
            },
            constructors {
                fn new(),
            },
            methods {
                static fn add(a: jint, b: jint) -> jint,
                fn square(x: jint) -> jint,
            },
        }

        /// Initialize all Java bindings in this module.
        ///
        /// This loads and caches JClass references and method/field IDs for all
        /// bindings in this module and its child modules.
        ///
        /// # Arguments
        ///
        /// * `env` - The JNI environment
        /// * `loader` - The LoaderContext to use for loading classes
        pub fn jni_init(env: &jni::Env, loader: &jni::LoaderContext) -> jni::errors::Result<()> {
            let _ = CalculatorAPI::get(env, loader)?;
            Ok(())
        }
    }

    /// Initialize all Java bindings in this module.
    ///
    /// This loads and caches JClass references and method/field IDs for all
    /// bindings in this module and its child modules.
    ///
    /// # Arguments
    ///
    /// * `env` - The JNI environment
    /// * `loader` - The LoaderContext to use for loading classes
    pub fn jni_init(env: &jni::Env, loader: &jni::LoaderContext) -> jni::errors::Result<()> {
        example::jni_init(env, loader)?;
        Ok(())
    }
}
```

### Using the Generated Bindings

```rust
use jni::JavaVM;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize the JVM
    let jvm = JavaVM::new(jni::InitArgsBuilder::new().build()?)?;
    let mut env = jvm.attach_current_thread()?;

    // Option 1: Use bindings directly (lazy initialization)
    let calc = com::example::Calculator::new(&mut env)?;
    let result = calc.square(&mut env, 5)?;
    println!("5 squared = {}", result);

    // Option 2: Pre-initialize all bindings for better performance
    let loader = jni::LoaderContext::system();
    com::jni_init(&env, &loader)?;

    // Now all classes/methods are cached for faster access
    let sum = com::example::Calculator::add(&mut env, 3, 4)?;
    println!("3 + 4 = {}", sum);

    Ok(())
}
```

The `jni_init` functions allow you to:
- Explicitly control when to load and cache classes + method/field IDs
- Use a specific `ClassLoader` that your bindings require
- Bulk initialize bindings for runtime testing of binding correctness
- Improve performance by pre-caching all JNI metadata at startup
```

## License

Licensed under either of

 * Apache License, Version 2.0, ([LICENSE-APACHE](../../LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
 * MIT license ([LICENSE-MIT](../../LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.
