use super::kind::ImportKind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanItem {
    pub kind: ImportKind,
    pub found: usize,
    /// How many of the found items already have a counterpart in Asteriden.
    pub conflicts: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportPlan {
    pub zed_found: bool,
    pub items: Vec<PlanItem>,
}

impl ImportPlan {
    /// Keeps only the kinds that the source actually has.
    pub fn new(zed_found: bool, items: impl IntoIterator<Item = PlanItem>) -> Self {
        Self {
            zed_found,
            items: items.into_iter().filter(|item| item.found > 0).collect(),
        }
    }

    pub fn can_import(&self) -> bool {
        self.zed_found && !self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: ImportKind, found: usize) -> PlanItem {
        PlanItem {
            kind,
            found,
            conflicts: 0,
        }
    }

    #[test]
    fn hides_missing_kinds() {
        let plan = ImportPlan::new(
            true,
            [item(ImportKind::Settings, 1), item(ImportKind::Themes, 0)],
        );
        assert_eq!(plan.items, vec![item(ImportKind::Settings, 1)]);
        assert!(plan.can_import());
    }

    #[test]
    fn nothing_to_import_without_items_or_zed() {
        assert!(!ImportPlan::new(true, []).can_import());
        assert!(!ImportPlan::new(false, [item(ImportKind::Settings, 1)]).can_import());
    }
}
