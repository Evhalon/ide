use std::path::Path;

use anyhow::Result;
use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};
use util::paths::normalize_path;

use crate::run_configurations::RunConfiguration;

/// Reads the Flutter run configurations of an Android Studio or IntelliJ file. `project_dir` is
/// the folder holding `.idea` or `.run`. Entrypoints are returned as absolute paths.
pub(crate) fn parse_idea_configurations(
    xml: &str,
    project_dir: &Path,
) -> Result<Vec<RunConfiguration>> {
    let mut reader = Reader::from_str(xml);
    let mut configurations = Vec::new();
    let mut current: Option<RunConfiguration> = None;
    loop {
        match reader.read_event()? {
            Event::Start(element) if element.name().as_ref() == b"configuration" => {
                current = flutter_configuration(&element, &reader)?;
            }
            Event::End(element) if element.name().as_ref() == b"configuration" => {
                configurations.extend(current.take());
            }
            Event::Start(element) | Event::Empty(element)
                if element.name().as_ref() == b"option" =>
            {
                if let Some(configuration) = &mut current {
                    read_option(configuration, &element, &reader, project_dir)?;
                }
            }
            Event::Eof => return Ok(configurations),
            _ => {}
        }
    }
}

fn flutter_configuration(
    element: &BytesStart,
    reader: &Reader<&[u8]>,
) -> Result<Option<RunConfiguration>> {
    let is_flutter =
        attribute(element, "type", reader)?.as_deref() == Some("FlutterRunConfigurationType");
    // Default entries are the templates for new configurations, not something to run.
    let is_template = attribute(element, "default", reader)?.as_deref() == Some("true");
    if !is_flutter || is_template {
        return Ok(None);
    }
    Ok(
        attribute(element, "name", reader)?.map(|name| RunConfiguration {
            name,
            ..Default::default()
        }),
    )
}

fn read_option(
    configuration: &mut RunConfiguration,
    element: &BytesStart,
    reader: &Reader<&[u8]>,
    project_dir: &Path,
) -> Result<()> {
    let (Some(name), Some(value)) = (
        attribute(element, "name", reader)?,
        attribute(element, "value", reader)?,
    ) else {
        return Ok(());
    };
    match name.as_str() {
        "additionalArgs" => {
            configuration.args = shlex::split(&value)
                .unwrap_or_else(|| value.split_whitespace().map(str::to_string).collect());
        }
        "buildFlavor" if !value.is_empty() => configuration.flavor = Some(value),
        "filePath" => {
            let path = value.replace("$PROJECT_DIR$", &project_dir.to_string_lossy());
            configuration.entrypoint = Some(normalize_path(Path::new(&path)));
        }
        _ => {}
    }
    Ok(())
}

fn attribute(element: &BytesStart, name: &str, reader: &Reader<&[u8]>) -> Result<Option<String>> {
    let Some(attribute) = element.try_get_attribute(name)? else {
        return Ok(None);
    };
    let value =
        attribute.decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())?;
    Ok(Some(value.into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use std::path::PathBuf;

    #[test]
    fn reads_flutter_configurations_only() {
        let configurations = parse_idea_configurations(
            r#"<project><component name="RunManager">
              <configuration default="true" type="FlutterRunConfigurationType" />
              <configuration name="Shell" type="ShConfigurationType">
                <option name="filePath" value="$PROJECT_DIR$/lib/main.dart" />
              </configuration>
              <configuration name="Staging &amp; web" type="FlutterRunConfigurationType">
                <option name="additionalArgs" value="-d chrome --web-browser-flag &quot;--a b&quot;" />
                <option name="buildFlavor" value="staging" />
                <option name="filePath" value="$PROJECT_DIR$/app/../app/lib/main_staging.dart" />
                <method v="2" />
              </configuration>
            </component></project>"#,
            Path::new("/work"),
        )
        .expect("valid XML");
        assert_eq!(
            configurations,
            [RunConfiguration {
                name: "Staging & web".to_string(),
                entrypoint: Some(PathBuf::from("/work/app/lib/main_staging.dart")),
                flavor: Some("staging".to_string()),
                args: ["-d", "chrome", "--web-browser-flag", "--a b"]
                    .map(str::to_string)
                    .to_vec(),
                device: None,
            }]
        );
    }

    #[test]
    fn rejects_malformed_files() {
        assert!(parse_idea_configurations("<project></component>", Path::new("/work")).is_err());
    }
}
