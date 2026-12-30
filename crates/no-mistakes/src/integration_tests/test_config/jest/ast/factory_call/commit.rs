use super::super::JestRawOptions;

pub(super) fn commit_candidate(options: &mut JestRawOptions, candidate: JestRawOptions) {
    if candidate.display_name.is_some() {
        options.display_name = candidate.display_name;
    }
    if candidate.root_dir.is_some() {
        options.root_dir = candidate.root_dir;
    }
    if candidate.roots.is_some() {
        options.roots = candidate.roots;
    }
    if candidate.test_match.is_some() {
        options.test_match = candidate.test_match;
    }
    if candidate.test_regex.is_some() {
        options.test_regex = candidate.test_regex;
    }
    if candidate.test_path_ignore_patterns.is_some() {
        options.test_path_ignore_patterns = candidate.test_path_ignore_patterns;
    }
    options.test_match_has_dynamic |= candidate.test_match_has_dynamic;
    options.test_regex_has_dynamic |= candidate.test_regex_has_dynamic;
    options.widen_for_plan |= candidate.widen_for_plan;
    options
        .written_test_matches
        .extend(candidate.written_test_matches);
    options.test_match_lines.extend(candidate.test_match_lines);
    options.setup_files.extend(candidate.setup_files);
    options.global_setup.extend(candidate.global_setup);
    options
        .explicit_setup_fields
        .extend(candidate.explicit_setup_fields);
    options.imported_configs.extend(candidate.imported_configs);
    options.mapper_unread |= candidate.mapper_unread;
    if candidate.explicit_module_name_mapper || !candidate.module_name_mapper.is_empty() {
        options.explicit_module_name_mapper = true;
        options.module_name_mapper = candidate.module_name_mapper;
    }
    if candidate.deadlines.case.is_some() {
        options.deadlines.case = candidate.deadlines.case;
    }
    if candidate.projects.is_some() {
        options.projects = candidate.projects;
    }
    options.unread.extend(candidate.unread);
    options.roots_unread |= candidate.roots_unread;
    options.partly_read |= candidate.partly_read;
}
