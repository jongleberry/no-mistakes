#[test]
fn try_install_shared_module_rejects_flag_mismatch_and_mutated_dep() {
    let dep = PathBuf::from("dep.mts");
    let target = PathBuf::from("target.mts");
    let ids = Arc::new(ModuleIds::new([dep.clone(), target.clone()]));
    let facts = QueryAnnotationFileFacts::default();
    let mut files = FxHashMap::default();
    files.insert(dep.clone(), make_file(&facts, Vec::new(), &ids));
    files.insert(target.clone(), make_file(&facts, Vec::new(), &ids));
    let mut dep_vals = FxHashMap::default();
    dep_vals.insert("x".into(), Value::Number(1));
    let dep_scope = Scope::from(dep_vals);
    let entries = dashmap::DashMap::new();
    entries.insert(
        ids.id(&target),
        SharedEntry::Pure(Arc::new(CachedModule {
            deps: vec![ids.id(&dep)],
            dep_refs: vec![(ids.id(&dep), 0)],
            dep_scopes: vec![dep_scope],
            own_scopes: vec![Scope::default()],
            reads_untrusted: true,
        })),
    );
    let shared = Arc::new(SharedInit {
        untrusted_array_intrinsics: false,
        eligible: FxHashSet::default(),
        direct_deps: FxHashMap::default(),
        entries,
    });
    let resolve = |_: &str, _: &std::path::Path| None;
    let try_install = |untrusted: bool, dep_x: i64| {
        let mut eval = evaluator::new(&files, resolve, untrusted);
        eval.modules.shared = Some(Arc::clone(&shared));
        let scope = Scope::from(FxHashMap::from_iter([("x".into(), Value::Number(dep_x))]));
        let dep_env = eval.environment_scope(scope);
        eval.modules.insert(ids.id(&dep), dep_env);
        eval.try_install_shared_module(&target, ids.id(&target))
            .is_some()
    };
    assert!(!try_install(true, 1));
    assert!(try_install(false, 1));
    assert!(!try_install(false, 2));
}

#[test]
fn build_handles_missing_module_ids_cyclic_candidates_and_non_verbose_notes() {
    let r1 = PathBuf::from("r1.mts");
    let r2 = PathBuf::from("r2.mts");
    let a = PathBuf::from("a.mts");
    let b = PathBuf::from("b.mts");
    let facts = QueryAnnotationFileFacts {
        precise_records: true,
        ..Default::default()
    };
    let mut no_ids = FxHashMap::default();
    no_ids.insert(
        r1.clone(),
        File {
            facts: &facts,
            module: Arc::new(Module::new(Arc::new(TsFileFacts::default()))),
            executors: FxHashSet::default(),
        },
    );
    let empty_failures = Default::default();
    let status = super::build(
        &no_ids,
        &[r1.clone(), r2.clone()],
        &|_, _| None,
        false,
        &empty_failures,
        None,
    );
    assert!(matches!(
        status,
        super::SharedInitStatus::Disabled {
            reason: "no_shared_imports"
        }
    ));
    assert_eq!(status.next_seed_root(&[]), None);

    let ids = Arc::new(ModuleIds::new([
        r1.clone(),
        r2.clone(),
        a.clone(),
        b.clone(),
    ]));
    let mut files = FxHashMap::default();
    files.insert(r1.clone(), make_file(&facts, vec!["./a.mts"], &ids));
    files.insert(r2.clone(), make_file(&facts, vec!["./a.mts"], &ids));
    files.insert(a.clone(), make_file(&facts, vec!["./b.mts"], &ids));
    files.insert(b.clone(), make_file(&facts, vec!["./a.mts"], &ids));
    let targets = FxHashMap::from_iter([("./a.mts", a.clone()), ("./b.mts", b.clone())]);
    let resolve = |specifier: &str, _: &std::path::Path| targets.get(specifier).cloned();
    let roots = [r1, r2];
    let status = super::build(&files, &roots, &resolve, false, &empty_failures, None);
    assert!(matches!(
        status,
        super::SharedInitStatus::Enabled { candidates: 2, .. }
    ));
    assert_eq!(status.next_seed_root(&roots), None);
    assert_eq!(status.shared().unwrap().cached_count(), 0);
    let quiet = no_mistakes_rule_kernel::diagnostics::InvocationObserver::new(false);
    quiet.record_note("ignored".into());
    super::record(&quiet, 0, 2, &status);
}
