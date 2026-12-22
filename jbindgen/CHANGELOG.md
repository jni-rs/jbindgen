<!-- markdownlint-disable MD022 MD024 MD032  -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/)
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

<!-- Use the following sections from the spec: https://keepachangelog.com/en/1.0.0/
  - Added for new features.
  - Changed for changes in existing functionality.
  - Deprecated for soon-to-be removed features.
  - Removed for now removed features.
  - Fixed for any bug fixes.
  - Security in case of vulnerabilities. -->

## [Unreleased]

### Fixed

- Android SDK bindings are generated in class name order, so repeated runs
  with the same input produce identical output.

## [0.2.0] - 2026-12-15

### Added

- `--api-check` and `Builder::android_api_check` generate runtime checks for
  Android platform levels and SDK extensions. The bindings skip JNI lookups
  for classes and members unavailable on the device
  ([#7](https://github.com/jni-rs/jbindgen/pull/7)).
- `Builder::requires` lets you set custom runtime checks for individual
  classes, constructors, methods and fields.
- The public `api_versions` module reads Metalava's `api-versions.xml`
  formats 2 through 4 and exposes class and member availability.
- `jbindgen java` now accepts source JARs alongside Java files and directories.

### Changed

- The minimum supported Rust version increased from 1.85 to 1.90.
- Bindings with runtime checks require `jni` 0.22.5 or later.
- Android SDK generation automatically uses Metalava history when available.
  `--api-versions` and `Builder::android_api_versions` can override the history
  file even without a runtime checker. Hidden API CSV filtering remains
  optional ([#12](https://github.com/jni-rs/jbindgen/pull/12)).
- Struct literals for `BindgenOptions` now need a `requirements` field.
  `BindingInfo` and `ModuleBinding` now include a `guarded` flag.

### Fixed

- Resolve inherited Android members through relationships found only in the
  SDK stubs. With runtime checks enabled, guard these relationships at the
  selected SDK level and omit declarations whose history remains unknown.
- Java fields and methods named after Rust keywords now generate valid
  bindings such as `r#type`, `r#move` and `r#match`. Keywords that cannot
  be raw identifiers get a trailing underscore, as in `self_`
  ([#8](https://github.com/jni-rs/jbindgen/pull/8)).
- Field getters and setters that conflict with other generated methods now
  gain trailing underscores until their names are unique. The generator
  warns when it renames an accessor ([#9](https://github.com/jni-rs/jbindgen/pull/9)).
- Skip `package-info.class` and `module-info.class` when generating bindings.
  Escape Rust keywords in class and package names and handle special characters
  in source JAR paths. ([#10](https://github.com/jni-rs/jbindgen/pull/10))

## [0.1.0] - 2026-04-05

Initial release of jbindgen

[Unreleased]: https://github.com/jni-rs/jbindgen/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/jni-rs/jbindgen/releases/tag/v0.2.0
[0.1.0]: https://github.com/jni-rs/jbindgen/releases/tag/v0.1.0

