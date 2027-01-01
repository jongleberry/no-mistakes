use super::TestFramework;
use crate::configured_plan_candidates::merge_selected;
use no_mistakes_core::config::v2::schema::{TestPlanGroup, TestPlanGroupType};
use no_mistakes_core::tests::SelectedTest;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[path = "targeted_triggers_select.rs"]
mod select;
pub(crate) use select::targeted_dependency_candidates;

pub(super) fn insert_synthesized_dependency_group(
    groups: &mut Vec<TestPlanGroup>,
    has_dependency_candidates: bool,
) -> Option<usize> {
    if !has_dependency_candidates
        || groups
            .iter()
            .any(|group| group.type_ == TestPlanGroupType::Dependencies)
    {
        return None;
    }
    let index = groups
        .iter()
        .position(|group| group.type_ == TestPlanGroupType::Sample)
        .unwrap_or(groups.len());
    groups.insert(
        index,
        TestPlanGroup {
            type_: TestPlanGroupType::Dependencies,
            ..TestPlanGroup::default()
        },
    );
    Some(index)
}

pub(super) struct TargetedOverlapRecovery {
    test_files: HashSet<String>,
    dependencies_have_run: bool,
}

impl TargetedOverlapRecovery {
    pub(super) fn new(targeted: &[SelectedTest]) -> Self {
        Self {
            test_files: targeted
                .iter()
                .map(|candidate| candidate.test_file.clone())
                .collect(),
            dependencies_have_run: false,
        }
    }

    pub(super) fn should_recover(
        &self,
        framework: TestFramework,
        group: TestPlanGroupType,
    ) -> bool {
        self.dependencies_have_run
            && (group == TestPlanGroupType::Direct
                || (framework == TestFramework::Playwright && group == TestPlanGroupType::Coverage))
    }

    pub(super) fn candidate_used_override(
        &self,
        used: &HashSet<String>,
        recover: bool,
    ) -> Option<HashSet<String>> {
        if !recover {
            return None;
        }
        Some(
            used.iter()
                .filter(|test_file| !self.test_files.contains(*test_file))
                .cloned()
                .collect(),
        )
    }

    pub(super) fn merge_existing(
        &self,
        root: &Path,
        candidates: &mut Vec<SelectedTest>,
        used: &HashSet<String>,
        selected: &mut BTreeMap<PathBuf, SelectedTest>,
    ) {
        for candidate in candidates
            .iter()
            .filter(|candidate| used.contains(&candidate.test_file))
        {
            if let Some(existing) = selected.get_mut(&no_mistakes_core::config::resolve(
                root,
                Path::new(&candidate.test_file),
            )) {
                merge_selected(existing, candidate);
                // An independent later group owns this test too, so keep
                // every discovered runner target when finalizing it.
                existing.targets.clear();
            }
        }
        candidates.retain(|candidate| !used.contains(&candidate.test_file));
    }

    pub(super) fn finish_group(&mut self, group: TestPlanGroupType) {
        self.dependencies_have_run |= group == TestPlanGroupType::Dependencies;
    }
}

pub(super) fn merge_targeted_candidates(
    root: &Path,
    candidates: &mut Vec<SelectedTest>,
    targeted: &[SelectedTest],
    used: &HashSet<String>,
    selected_map: &mut BTreeMap<PathBuf, SelectedTest>,
) {
    for targeted_test in targeted {
        if used.contains(&targeted_test.test_file) {
            if let Some(existing) = selected_map.get_mut(&no_mistakes_core::config::resolve(
                root,
                Path::new(&targeted_test.test_file),
            )) {
                // An independent group selected this test, so its execution is
                // not restricted to the configured-trigger target subset.
                let mut reasons_only = targeted_test.clone();
                reasons_only.targets.clear();
                merge_selected(existing, &reasons_only);
            }
            continue;
        }
        if let Some(existing) = candidates
            .iter_mut()
            .find(|candidate| candidate.test_file == targeted_test.test_file)
        {
            // A graph reason selects every owner. Two targeted reasons select their union.
            let mut next = targeted_test.clone();
            if existing.targets.is_empty() {
                next.targets.clear();
            }
            merge_selected(existing, &next);
        } else {
            candidates.push(targeted_test.clone());
        }
    }
}
