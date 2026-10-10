use anyhow::{bail, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::BTreeMap;

/// Names and metadata from either a Sims3Pack's outer XML or an embedded DBPF manifest.
#[derive(Debug, Clone, Default)]
pub struct ManifestInfo {
    pub paid_content: bool,
    pub package_title: Option<String>,
    pub display_name: Option<String>,
    pub localized_names: BTreeMap<String, String>,
    /// Key string formatted like `0xTTTTTTTT-0xGGGGGGGG-0xIIIIIIIIIIIIIIII`
    pub thumbnail_key: Option<String>,
}

fn clean_manifest_text(value: &str) -> String {
    let mut text = value.trim();
    for prefix in ["<![CDATA[", "![CDATA[", "[CDATA["] {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest;
            break;
        }
    }
    for suffix in ["]]>", "]]"] {
        if let Some(rest) = text.strip_suffix(suffix) {
            text = rest;
            break;
        }
    }
    text.trim().to_string()
}

impl ManifestInfo {
    /// Mirror the Manager: localized title for the interface language, then package title,
    /// then display name. A missing language does not suppress a valid unlocalized name.
    pub fn best_name(&self, language: &str) -> Option<String> {
        let language = language.trim().to_ascii_lowercase();
        let language = language.split(['-', '_']).next().unwrap_or("en");
        let preferred: &[&str] = match language {
            "pt" => &["pt-BR", "pt-PT", "pt"],
            "es" => &["es-ES", "es-MX", "es"],
            "en" => &["en-US", "en-GB", "en"],
            _ => &[],
        };
        for wanted in preferred {
            if let Some((_, name)) = self.localized_names.iter()
                .find(|(locale, _)| locale.eq_ignore_ascii_case(wanted))
            {
                let cleaned = clean_manifest_text(name);
                if !cleaned.is_empty() {
                    return Some(cleaned);
                }
            }
        }
        if let Some((_, name)) = self.localized_names.iter()
            .find(|(locale, _)| locale.to_ascii_lowercase().starts_with(language))
        {
            let cleaned = clean_manifest_text(name);
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
        self.package_title.as_deref()
            .map(clean_manifest_text)
            .filter(|name| !name.is_empty())
            .or_else(|| self.display_name.as_deref()
                .map(clean_manifest_text)
                .filter(|name| !name.is_empty()))
    }
}

pub fn parse_manifest(xml: &str) -> Result<ManifestInfo> {
    let mut reader = Reader::from_str(xml);
    reader.trim_text(true);

    let mut buf = Vec::new();
    let mut info = ManifestInfo::default();
    let mut in_manifest = false;
    let mut in_localized_names = false;
    let mut in_packaged_file = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_ascii_lowercase();
                match tag.as_str() {
                    "manifest" => {
                        in_manifest = true;
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref().eq_ignore_ascii_case(b"paidcontent") {
                                info.paid_content = attr
                                    .decode_and_unescape_value(&reader)
                                    .unwrap_or_default()
                                    .eq_ignore_ascii_case("true");
                            }
                        }
                    }
                    "packagedfile" => in_packaged_file = true,
                    "localizednames" if !in_packaged_file => in_localized_names = true,
                    "localizedname" if in_localized_names && !in_packaged_file => {
                        let locale = e.attributes().flatten()
                            .find(|attr| attr.key.as_ref().eq_ignore_ascii_case(b"language"))
                            .and_then(|attr| attr.decode_and_unescape_value(&reader).ok())
                            .map(|text| text.to_string())
                            .unwrap_or_default();
                        let name = reader.read_text(e.name()).unwrap_or_default();
                        let name = clean_manifest_text(&name);
                        if !locale.trim().is_empty() && !name.is_empty() {
                            info.localized_names.insert(locale, name);
                        }
                    }
                    "packagetitle" if !in_packaged_file => {
                        let name = reader.read_text(e.name()).unwrap_or_default();
                        let name = clean_manifest_text(&name);
                        if !name.is_empty() {
                            info.package_title = Some(name);
                        }
                    }
                    "displayname" if !in_packaged_file => {
                        let name = reader.read_text(e.name()).unwrap_or_default();
                        let name = clean_manifest_text(&name);
                        if !name.is_empty() {
                            info.display_name = Some(name);
                        }
                    }
                    "thumbnail" if in_manifest && !in_packaged_file => {
                        let value = reader.read_text(e.name()).unwrap_or_default();
                        let parts = value.trim().to_ascii_uppercase()
                            .split(':').map(str::to_string).collect::<Vec<_>>();
                        if parts.len() == 3 {
                            info.thumbnail_key = Some(format!(
                                "0x{:0>8}-0x{:0>8}-0x{:0>16}", parts[0], parts[1], parts[2]
                            ));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                match String::from_utf8_lossy(e.name().as_ref()).to_ascii_lowercase().as_str() {
                    "manifest" => in_manifest = false,
                    "localizednames" => in_localized_names = false,
                    "packagedfile" => in_packaged_file = false,
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => bail!("XML parse error: {e}"),
            _ => {}
        }
        buf.clear();
    }

    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_manager_language_priority() {
        let xml = r#"<Sims3Pack><Manifest><PackageTitle>Original Set</PackageTitle>
          <DisplayName>Other Display</DisplayName><LocalizedNames>
          <LocalizedName Language="en-US">English Set</LocalizedName>
          <LocalizedName Language="pt-BR">Conjunto Brasileiro</LocalizedName>
          <LocalizedName Language="es-ES">Conjunto Español</LocalizedName>
          </LocalizedNames></Manifest></Sims3Pack>"#;
        let info = parse_manifest(xml).unwrap();
        assert_eq!(info.best_name("pt"), Some("Conjunto Brasileiro".into()));
        assert_eq!(info.best_name("es"), Some("Conjunto Español".into()));
        assert_eq!(info.best_name("en"), Some("English Set".into()));
        assert_eq!(info.best_name("fr"), Some("Original Set".into()));
    }

    #[test]
    fn unlocalized_names_and_cdata_fallback() {
        let xml = "<Manifest><PackageTitle><![CDATA[  World Name  ]]></PackageTitle></Manifest>";
        assert_eq!(parse_manifest(xml).unwrap().best_name("pt"), Some("World Name".into()));
    }

    #[test]
    fn packaged_file_name_does_not_override_manifest_name() {
        let xml = "<Sims3Pack><Manifest><PackageTitle>World</PackageTitle></Manifest><PackagedFile><Name>bad.package</Name><DisplayName>Bad</DisplayName></PackagedFile></Sims3Pack>";
        assert_eq!(parse_manifest(xml).unwrap().best_name("en"), Some("World".into()));
    }
}
