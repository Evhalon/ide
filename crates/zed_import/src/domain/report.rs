use super::kind::ImportKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportOutcome {
    pub kind: ImportKind,
    pub imported: usize,
    /// Already in Asteriden, so left as they were.
    pub kept: usize,
    /// Passwords and tokens removed from what was imported.
    pub secrets_left_out: usize,
    pub errors: Vec<String>,
}

impl ImportOutcome {
    pub fn new(kind: ImportKind) -> Self {
        Self {
            kind,
            imported: 0,
            kept: 0,
            secrets_left_out: 0,
            errors: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.imported == 0 && self.kept == 0 && self.errors.is_empty()
    }

    pub fn title(&self) -> String {
        self.kind.label(self.imported.max(self.kept))
    }

    pub fn status(&self) -> String {
        match (self.imported, self.kept) {
            (0, 0) => "Not imported".into(),
            (0, _) => "Already in Asteriden".into(),
            (_, 0) => "Imported".into(),
            (_, kept) => format!("Imported, {kept} already in Asteriden"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub outcomes: Vec<ImportOutcome>,
}

impl ImportReport {
    pub fn push(&mut self, outcome: ImportOutcome) {
        if !outcome.is_empty() {
            self.outcomes.push(outcome);
        }
    }

    pub fn imported(&self, kind: ImportKind) -> usize {
        self.outcomes
            .iter()
            .filter(|outcome| outcome.kind == kind)
            .map(|outcome| outcome.imported)
            .sum()
    }

    pub fn secrets_left_out(&self) -> usize {
        self.outcomes.iter().map(|o| o.secrets_left_out).sum()
    }
}
