//! Public SDK history from Metalava's `data/api-versions.xml`.
//!
//! Names use JVM internal form (`android/os/Build$VERSION`). Methods include
//! their full descriptor, including return type. Fields use just their name.

use crate::{Error, Result};
use roxmltree::Node;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::str::FromStr;

/// Android platform level. Minor releases such as 36.1 start with XML v4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ApiLevel {
    pub major: u32,
    pub minor: u32,
}

impl FromStr for ApiLevel {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        let (major, minor) = value.split_once('.').unwrap_or((value, "0"));
        let parse = |s: &str| {
            s.parse()
                .map_err(|_| Error::AndroidSdk(format!("invalid API level {value:?}")))
        };
        Ok(Self {
            major: parse(major)?,
            minor: parse(minor)?,
        })
    }
}

/// API history for a class, declared member or inheritance edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Availability {
    pub since: ApiLevel,
    pub deprecated: Option<ApiLevel>,
    /// First platform release where the API is absent.
    pub removed: Option<ApiLevel>,
    /// Alternative SDK extension IDs and their minimum extension versions.
    pub extensions: Vec<(u32, u32)>,
}

impl Availability {
    fn parse(node: Node, parent: Option<&Self>) -> Result<Self> {
        let level = |attr| node.attribute(attr).map(ApiLevel::from_str).transpose();
        let mut since = level("since")?
            .or_else(|| parent.map(|p| p.since))
            .ok_or_else(|| {
                Error::AndroidSdk(format!("missing since for {}", name(node).unwrap_or("?")))
            })?;
        let mut extensions = Vec::new();
        if let Some(sdks) = node.attribute("sdks") {
            for entry in sdks.split(',').filter(|s| !s.is_empty()) {
                let invalid = || Error::AndroidSdk(format!("invalid SDK entry {entry:?}"));
                let (id, version) = entry.split_once(':').ok_or_else(invalid)?;
                let id = id.parse().map_err(|_| invalid())?;
                if id == 0 {
                    since = version.parse()?;
                } else {
                    extensions.push((id, version.parse().map_err(|_| invalid())?));
                }
            }
        } else if let Some(parent) = parent {
            extensions.clone_from(&parent.extensions);
        }
        Ok(Self {
            since,
            deprecated: level("deprecated")?,
            removed: level("removed")?,
            extensions,
        })
    }
}

fn name<'a>(node: Node<'a, '_>) -> Result<&'a str> {
    node.attribute("name")
        .ok_or_else(|| Error::AndroidSdk(format!("missing name on <{}>", node.tag_name().name())))
}

/// History for one class. Inherited members may be recorded only on a parent.
#[derive(Debug)]
pub struct ClassHistory {
    pub availability: Availability,
    pub members: BTreeMap<String, Availability>,
    pub parents: BTreeMap<String, Availability>,
}

/// Index of public classes and their members, independent of hidden API policy.
#[derive(Debug)]
pub struct ApiVersions {
    classes: HashMap<String, ClassHistory>,
}

impl ApiVersions {
    /// Read an SDK platform's API history.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let xml = std::fs::read_to_string(path)
            .map_err(|e| Error::AndroidSdk(format!("{}: {e}", path.display())))?;
        xml.parse()
    }

    /// Look up a class by JVM internal name.
    pub fn class(&self, name: &str) -> Option<&ClassHistory> {
        self.classes.get(name)
    }

    /// Find all paths to a member, including inheritance constraints.
    /// Each path is a conjunction of class, edge and member requirements.
    pub fn member_paths(&self, class: &str, member: &str) -> Vec<Vec<&Availability>> {
        let mut paths = Vec::new();
        self.visit(class, member, &mut Vec::new(), &mut paths);
        paths
    }

    fn visit<'a>(
        &'a self,
        class: &str,
        member: &str,
        path: &mut Vec<&'a Availability>,
        paths: &mut Vec<Vec<&'a Availability>>,
    ) {
        let Some(info) = self.class(class) else {
            return;
        };
        // Protect against malformed cyclic hierarchies.
        if path.iter().any(|a| std::ptr::eq(*a, &info.availability)) {
            return;
        }
        path.push(&info.availability);
        if let Some(api) = info.members.get(member) {
            path.push(api);
            paths.push(path.clone());
            path.pop();
        } else if !member.starts_with("<init>(") {
            for (parent, edge) in &info.parents {
                path.push(edge);
                self.visit(parent, member, path, paths);
                path.pop();
            }
        }
        path.pop();
    }
}

impl FromStr for ApiVersions {
    type Err = Error;

    fn from_str(xml: &str) -> Result<Self> {
        let doc = roxmltree::Document::parse(xml)
            .map_err(|e| Error::AndroidSdk(format!("api-versions.xml: {e}")))?;
        let root = doc.root_element();
        if !root.has_tag_name("api") || !matches!(root.attribute("version"), Some("2" | "3" | "4"))
        {
            return Err(Error::AndroidSdk(
                "expected api-versions.xml format 2, 3 or 4".into(),
            ));
        }
        let mut classes = HashMap::new();
        for node in root.children().filter(|n| n.has_tag_name("class")) {
            let mut class = ClassHistory {
                availability: Availability::parse(node, None)?,
                members: BTreeMap::new(),
                parents: BTreeMap::new(),
            };
            for child in node.children().filter(Node::is_element) {
                let entries = match child.tag_name().name() {
                    "method" | "field" => &mut class.members,
                    "extends" | "implements" => &mut class.parents,
                    _ => continue,
                };
                entries.insert(
                    name(child)?.to_owned(),
                    Availability::parse(child, Some(&class.availability))?,
                );
            }
            classes.insert(name(node)?.to_owned(), class);
        }
        Ok(Self { classes })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_overloads_inheritance_and_extensions() {
        let api: ApiVersions = r#"<api version="4">
            <class name="p/Parent" since="10">
                <method name="&lt;init>()V"/>
                <method name="write(I)V" deprecated="33"/>
                <method name="write([B)V" since="33" removed="36.1" sdks="30:4,0:33"/>
            </class>
            <class name="p/Outer$Inner" since="21">
                <implements name="p/Parent" since="25"/>
                <field name="FLAG" since="36.1"/>
            </class>
        </api>"#
            .parse()
            .unwrap();
        let child = "p/Outer$Inner";
        let paths = api.member_paths(child, "write([B)V");
        let path = &paths[0];
        assert_eq!(path[1].since.major, 25);
        assert_eq!(path[3].since.major, 33);
        assert_eq!(path[3].removed.unwrap().minor, 1);
        assert_eq!(path[3].extensions, [(30, 4)]);
        assert!(api.member_paths(child, "<init>()V").is_empty());
        assert!(api.member_paths(child, "write()V").is_empty());
        let parent = api.class("p/Parent").unwrap();
        assert_eq!(parent.members["write(I)V"].since.major, 10);
        assert_eq!(parent.members["write(I)V"].deprecated.unwrap().major, 33);
        assert_eq!(api.class(child).unwrap().members["FLAG"].since.minor, 1);
    }

    #[test]
    fn rejects_invalid_metadata() {
        for xml in [
            r#"<api version="3"><class name="A" since="x"/></api>"#,
            r#"<api version="2"><class name="A"/></api>"#,
            "<broken>",
        ] {
            assert!(xml.parse::<ApiVersions>().is_err());
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires installed Android SDK platforms"]
fn installed_platform_histories() {
    let Ok(sdk) = crate::AndroidSdk::from_env(36) else {
        return;
    };
    for entry in std::fs::read_dir(sdk.sdk_path.join("platforms")).unwrap() {
        let file = entry.unwrap().path().join("data/api-versions.xml");
        if file.exists() {
            eprintln!("Testing {}", file.display());
            let history = ApiVersions::from_file(file).unwrap();
            assert!(history.class("java/lang/Object").is_some());
        }
    }
}
