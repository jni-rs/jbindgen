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

### Changed
- Android SDK generation automatically uses Metalava history when available.
  `--api-versions` and `Builder::android_api_versions` also work without a runtime
  checker. Hidden API CSV filtering remains optional.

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

[Unreleased]: https://github.com/jni-rs/jni-rs/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/jni-rs/jni-rs/releases/tag/v0.1.0

