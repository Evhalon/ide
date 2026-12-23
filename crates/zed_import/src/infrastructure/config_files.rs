use std::{fs, io::ErrorKind, path::Path};

use anyhow::{Context as _, Result};

use super::{locations::Locations, safe_writer::SafeWriter};
use crate::domain::{
    kind::ImportKind,
    merge_text::{MergedText, merge_json_text, merge_plain_text},
    plan::PlanItem,
    report::ImportOutcome,
};

pub struct ConfigFile {
    pub kind: ImportKind,
    pub name: &'static str,
    /// What Asteriden writes by itself when the file is first opened.
    pub pristine: String,
}

pub fn config_files() -> Vec<ConfigFile> {
    let file = |kind, name, pristine: std::borrow::Cow<'static, str>| ConfigFile {
        kind,
        name,
        pristine: pristine.into_owned(),
    };
    vec![
        file(
            ImportKind::Settings,
            "settings.json",
            settings::initial_user_settings_content(),
        ),
        file(
            ImportKind::Keymap,
            "keymap.json",
            settings::initial_keymap_content(),
        ),
        file(
            ImportKind::Tasks,
            "tasks.json",
            settings::initial_tasks_content(),
        ),
        file(
            ImportKind::DebugConfigs,
            "debug.json",
            settings::initial_debug_tasks_content(),
        ),
        file(ImportKind::AgentInstructions, "AGENTS.md", "".into()),
    ]
}

impl ConfigFile {
    pub fn plan(&self, source: &Locations, target: &Locations) -> PlanItem {
        let has_content = |folder: &Path| {
            fs::metadata(folder.join(self.name))
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
        };
        PlanItem {
            kind: self.kind,
            found: has_content(&source.config) as usize,
            conflicts: has_content(&target.config) as usize,
        }
    }

    pub fn import(
        &self,
        source: &Locations,
        target: &Locations,
        writer: &SafeWriter,
    ) -> ImportOutcome {
        let mut outcome = ImportOutcome::new(self.kind);
        match self.merge(source, target, writer) {
            Ok(None) => {}
            Ok(Some((changed, secrets))) => {
                outcome.imported = changed as usize;
                outcome.kept = !changed as usize;
                outcome.secrets_left_out = secrets;
            }
            Err(error) => outcome.errors.push(format!("{}: {error:#}", self.name)),
        }
        outcome
    }

    /// Returns whether the file changed and how many secrets were left out.
    fn merge(
        &self,
        source: &Locations,
        target: &Locations,
        writer: &SafeWriter,
    ) -> Result<Option<(bool, usize)>> {
        let Some(imported) = read(&source.config.join(self.name))? else {
            return Ok(None);
        };
        if imported.trim().is_empty() {
            return Ok(None);
        }
        let path = target.config.join(self.name);
        let existing = read(&path)?;
        let merged = if self.kind == ImportKind::AgentInstructions {
            MergedText {
                text: merge_plain_text(existing.as_deref(), &imported),
                secrets_left_out: 0,
            }
        } else {
            merge_json_text(existing.as_deref(), &imported, &self.pristine)?
        };
        let changed = existing.as_deref() != Some(merged.text.as_str());
        if changed {
            writer.write(&path, merged.text.as_bytes())?;
        }
        Ok(Some((changed, merged.secrets_left_out)))
    }
}

fn read(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Could not read {}", path.display())),
    }
}
