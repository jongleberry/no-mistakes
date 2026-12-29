impl GraphFiles {
    pub(crate) fn apply_filesystem_config(
        &mut self,
        skip_directories: &[String],
        follow_build_output: bool,
    ) {
        let SkippedCandidateSource::Deferred {
            visible_paths,
            skip_directories: current,
            follow_build_output: current_follow,
        } = &mut self.skipped.source
        else {
            return;
        };
        if current.as_ref() == skip_directories && *current_follow == follow_build_output {
            return;
        }
        if current.as_ref() == skip_directories && *current_follow && !follow_build_output {
            *current_follow = false;
            self.skipped.withheld_build_output_mask =
                self.skipped.candidate_dir_mask & crate::codebase::ts_source::BUILD_OUTPUT_DIR_MASK;
            self.skipped.candidate_dir_mask = if self.skipped.fixtures_outside_build_output {
                crate::codebase::ts_source::FIXTURES_DIR_BIT
            } else {
                0
            };
            self.forget_skipped_resolution();
            return;
        }
        let masks = crate::codebase::ts_source::skipped_import_candidate_dir_masks(
            &self.skipped.root,
            skip_directories,
            follow_build_output,
            visible_paths,
        );
        if masks.admittable == 0 && masks.withheld_build_output == 0 {
            let emitted_outputs = std::sync::Arc::clone(&self.skipped.emitted_outputs);
            self.skipped = SkippedFiles { emitted_outputs, ..SkippedFiles::default() };
        } else {
            *current = skip_directories.into();
            *current_follow = follow_build_output;
            self.skipped.candidate_dir_mask = masks.admittable;
            self.skipped.withheld_build_output_mask = masks.withheld_build_output;
            self.skipped.fixtures_outside_build_output = masks.fixtures_outside_build_output;
            self.forget_skipped_resolution();
        }
    }

    pub(crate) fn skipped_root(&self) -> &Path {
        &self.skipped.root
    }

    pub(crate) fn has_skipped_candidates(&self) -> bool {
        self.skipped.candidate_dir_mask != 0 || !self.skipped.emitted_outputs.is_empty()
    }

    pub(crate) fn has_any_skipped_or_withheld_candidates(&self) -> bool {
        self.skipped.candidate_dir_mask != 0
            || self.skipped.withheld_build_output_mask != 0
            || !self.skipped.emitted_outputs.is_empty()
    }

    pub(crate) fn unscanned_build_output(&self) -> bool {
        let SkippedCandidateSource::Deferred {
            visible_paths,
            skip_directories,
            ..
        } = &self.skipped.source
        else {
            return false;
        };
        crate::codebase::ts_source::build_output_candidates(
            &self.skipped.root,
            visible_paths,
            skip_directories,
        )
        .any(|path| !self.contains_visible(path))
    }

    pub(crate) fn withheld_build_output_mask(&self) -> u8 {
        self.skipped.withheld_build_output_mask
    }

    pub(crate) fn materialize_withheld_build_output_files(&self) -> crate::fx::PathSet {
        let mask = self.skipped.withheld_build_output_mask;
        if mask == 0 {
            return crate::fx::PathSet::default();
        }
        match &self.skipped.source {
            SkippedCandidateSource::Empty => crate::fx::PathSet::default(),
            SkippedCandidateSource::Deferred {
                visible_paths,
                skip_directories,
                ..
            } => crate::codebase::ts_source::discover_withheld_build_output_files(
                &self.skipped.root,
                skip_directories,
                mask,
                visible_paths,
            ),
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "skipped_state_config_tests.rs"]
mod state_config_tests;
