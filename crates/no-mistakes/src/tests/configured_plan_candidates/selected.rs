// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
fn sample_candidates(
    root: &Path,
    all_tests: &[PathBuf],
    used: &HashSet<String>,
) -> Vec<SelectedTest> {
    all_tests
        .iter()
        .filter_map(|test| {
            let rel = relative_path(root, test);
            (!used.contains(&rel)).then(|| SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: rel.clone(),
                confidence: Confidence::Low,
                targets: Vec::new(),
                reasons: vec![ImpactReason {
                    changed_file: "*sample*".to_string(),
                    path: vec![rel],
                    via: vec!["sample".to_string()],
                    via_details: Vec::new(),
                }],
            })
        })
        .collect()
}
pub(super) fn stable_take(mut candidates: Vec<SelectedTest>, limit: usize) -> Vec<SelectedTest> {
    candidates.sort_by(|a, b| stable_test_key(&a.test_file).cmp(&stable_test_key(&b.test_file)));
    candidates.truncate(limit);
    candidates.sort_by(|a, b| a.test_file.cmp(&b.test_file));
    candidates
}
pub(super) fn first_take(mut candidates: Vec<SelectedTest>, limit: usize) -> Vec<SelectedTest> {
    candidates.truncate(limit);
    candidates
}
fn stable_test_key(path: &str) -> (u64, &str) {
    let mut hash = 14_695_981_039_346_656_037_u64;
    for byte in path.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    (hash, path)
}
pub(super) fn selected_from_paths(
    root: &Path,
    tests: &[PathBuf],
    via: &str,
    changed_file: Option<&PathBuf>,
) -> Vec<SelectedTest> {
    let changed = changed_file
        .map(|path| relative_path(root, path))
        .unwrap_or_else(|| "*all*".to_string());
    tests
        .iter()
        .map(|test| {
            let rel = relative_path(root, test);
            SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: rel.clone(),
                confidence: Confidence::High,
                targets: Vec::new(),
                reasons: vec![ImpactReason {
                    changed_file: changed.clone(),
                    path: vec![changed.clone(), rel],
                    via: vec![via.to_string()],
                    via_details: Vec::new(),
                }],
            }
        })
        .collect()
}
pub(super) fn merge_selected(existing: &mut SelectedTest, next: &SelectedTest) {
    if next.confidence > existing.confidence {
        existing.confidence = next.confidence;
    }
    for reason in &next.reasons {
        if !existing.reasons.contains(reason) {
            existing.reasons.push(reason.clone());
        }
    }
    for target in &next.targets {
        if !existing.targets.contains(target) {
            existing.targets.push(target.clone());
        }
    }
    existing.targets.sort();
}
