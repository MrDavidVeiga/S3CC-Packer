use std::collections::HashSet;

use sims3_core::dbpf::DBPF;

pub const MANIFEST_TYPE: u32 = 0x0333406C;
pub const MANIFEST_GROUP: u32 = 0x56534733;
pub const MANIFEST_INSTANCE: u64 = 0x56454947414D4E46;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestAnchor {
    pub kind: String,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestResource {
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestPackage {
    pub id: u32,
    pub name: String,
    pub original_size: u64,
    pub anchors: Vec<ManifestAnchor>,
    pub resources: Vec<ManifestResource>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeManifest {
    pub version: u32,
    pub packages: Vec<ManifestPackage>,
}

pub fn is_manifest_tgi(resource_type: u32, group: u32, instance: u64) -> bool {
    resource_type == MANIFEST_TYPE && group == MANIFEST_GROUP && instance == MANIFEST_INSTANCE
}

fn xml_unescape(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&amp;", "&")
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(xml_unescape(&rest[..end]))
}

impl MergeManifest {
    pub fn from_xml(data: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(data)
            .map_err(|_| "Merge Manifest is not valid UTF-8.".to_string())?;
        let root_pos = text
            .find("<VeigaS3CCMergeManifest")
            .ok_or_else(|| "Invalid Merge Manifest: root not found.".to_string())?;
        let root_end = text[root_pos..]
            .find('>')
            .map(|value| root_pos + value + 1)
            .ok_or_else(|| "Invalid Merge Manifest: incomplete root.".to_string())?;
        let root_tag = &text[root_pos..root_end];
        let version = attr(root_tag, "version")
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(1);

        let mut packages = Vec::new();
        let mut cursor = root_end;
        while let Some(relative_start) = text[cursor..].find("<Package ") {
            let start = cursor + relative_start;
            let open_end = text[start..]
                .find('>')
                .map(|value| start + value + 1)
                .ok_or_else(|| "Invalid Merge Manifest: incomplete Package.".to_string())?;
            let close = text[open_end..]
                .find("</Package>")
                .map(|value| open_end + value)
                .ok_or_else(|| "Invalid Merge Manifest: missing Package close tag.".to_string())?;
            let tag = &text[start..open_end];
            let body = &text[open_end..close];

            let id = attr(tag, "id")
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or((packages.len() + 1) as u32);
            let name = attr(tag, "name").unwrap_or_else(|| format!("Package_{id}.package"));
            let original_size = attr(tag, "originalSize")
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0);

            let mut anchors = Vec::new();
            let mut anchor_cursor = 0usize;
            while let Some(relative) = body[anchor_cursor..].find("<Anchor ") {
                let anchor_start = anchor_cursor + relative;
                let anchor_end = body[anchor_start..]
                    .find('>')
                    .map(|value| anchor_start + value + 1)
                    .ok_or_else(|| "Invalid Merge Manifest: incomplete Anchor.".to_string())?;
                let anchor_tag = &body[anchor_start..anchor_end];
                if let (Some(kind), Some(key)) = (attr(anchor_tag, "kind"), attr(anchor_tag, "key"))
                {
                    anchors.push(ManifestAnchor { kind, key });
                }
                anchor_cursor = anchor_end;
            }

            let mut resources = Vec::new();
            let mut resource_cursor = 0usize;
            while let Some(relative) = body[resource_cursor..].find("<Resource ") {
                let resource_start = resource_cursor + relative;
                let resource_end = body[resource_start..]
                    .find('>')
                    .map(|value| resource_start + value + 1)
                    .ok_or_else(|| "Invalid Merge Manifest: incomplete Resource.".to_string())?;
                let resource_tag = &body[resource_start..resource_end];
                if let Some(key) = attr(resource_tag, "key") {
                    resources.push(ManifestResource { key });
                }
                resource_cursor = resource_end;
            }

            packages.push(ManifestPackage {
                id,
                name,
                original_size,
                anchors,
                resources,
            });
            cursor = close + "</Package>".len();
        }

        Ok(Self { version, packages })
    }

    pub fn package_for_selected_keys(&self, selected_keys: &[String]) -> Option<&ManifestPackage> {
        let selected = selected_keys
            .iter()
            .flat_map(|key| key.split("||"))
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .collect::<HashSet<_>>();

        let anchor_matches = self
            .packages
            .iter()
            .filter(|package| {
                package
                    .anchors
                    .iter()
                    .any(|anchor| selected.contains(anchor.key.as_str()))
            })
            .collect::<Vec<_>>();
        if anchor_matches.len() == 1 {
            return anchor_matches.into_iter().next();
        }
        if anchor_matches.len() > 1 {
            return None;
        }

        let resource_matches = self
            .packages
            .iter()
            .filter(|package| {
                package
                    .resources
                    .iter()
                    .any(|resource| selected.contains(resource.key.as_str()))
            })
            .collect::<Vec<_>>();
        (resource_matches.len() == 1)
            .then(|| resource_matches.into_iter().next())
            .flatten()
    }

    pub fn validate_keys(&self, available_keys: &HashSet<String>) -> Result<(), String> {
        for package in &self.packages {
            for anchor in &package.anchors {
                if !available_keys.contains(&anchor.key) {
                    return Err(format!(
                        "Merge Manifest anchor {} from {} is missing.",
                        anchor.key, package.name
                    ));
                }
            }
            for resource in &package.resources {
                if !available_keys.contains(&resource.key) {
                    return Err(format!(
                        "Merge Manifest resource {} from {} is missing.",
                        resource.key, package.name
                    ));
                }
            }
        }
        Ok(())
    }
}

pub fn read_from_dbpf(package: &DBPF<'_>) -> Result<Option<MergeManifest>, String> {
    let Some(entry) = package
        .files
        .iter()
        .find(|entry| is_manifest_tgi(entry.resource_type, entry.resource_group, entry.instance))
    else {
        return Ok(None);
    };
    MergeManifest::from_xml(entry.data()).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_original_package_by_anchor_before_shared_resource() {
        let manifest = MergeManifest {
            version: 1,
            packages: vec![
                ManifestPackage {
                    id: 1,
                    name: "A.package".into(),
                    original_size: 1,
                    anchors: vec![ManifestAnchor {
                        kind: "CASP".into(),
                        key: "0x034AEECB-0x00000000-0x0000000000000001".into(),
                    }],
                    resources: vec![ManifestResource {
                        key: "0x00B2D882-0x00000000-0x00000000000000AA".into(),
                    }],
                },
                ManifestPackage {
                    id: 2,
                    name: "B.package".into(),
                    original_size: 1,
                    anchors: vec![ManifestAnchor {
                        kind: "CASP".into(),
                        key: "0x034AEECB-0x00000000-0x0000000000000002".into(),
                    }],
                    resources: vec![ManifestResource {
                        key: "0x00B2D882-0x00000000-0x00000000000000AA".into(),
                    }],
                },
            ],
        };

        let selected = vec!["0x034AEECB-0x00000000-0x0000000000000002".to_string()];
        assert_eq!(
            manifest.package_for_selected_keys(&selected).unwrap().name,
            "B.package"
        );

        let shared = vec!["0x00B2D882-0x00000000-0x00000000000000AA".to_string()];
        assert!(manifest.package_for_selected_keys(&shared).is_none());
    }
}
