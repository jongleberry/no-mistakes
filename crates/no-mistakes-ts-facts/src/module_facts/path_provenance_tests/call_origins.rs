use super::*;

#[test]
fn origins_follow_getters_owned_lets_and_parameters_but_nothing_else() {
    let read = read("origins.mjs");
    let env = |needle: &str| read.origin(needle).env;
    assert_eq!(env("readdirSync(decl())").as_deref(), Some("A"));
    assert_eq!(env("readdirSync(expr())").as_deref(), Some("B"));
    assert_eq!(env("readdirSync(arrow())").as_deref(), Some("C"));
    assert_eq!(env("readdirSync(block())").as_deref(), Some("D"));
    assert_eq!(env("readdirSync(twice())").as_deref(), Some("G"));
    assert_eq!(env("readdirSync(process.env.H").as_deref(), Some("H"));
    for unknown in [
        "readdirSync(withArg(1))",
        "readdirSync(gen())",
        "readdirSync(missing())",
        "readdirSync(argArrow())",
        "readdirSync(noReturn())",
        "readdirSync(notFunction())",
        "readdirSync(resty())",
        "readdirSync(restArrow())",
        "readdirSync(\"x\" && process.env.I)",
        "readdirSync(process.env[String(1)])",
        "readdirSync(process.env.J && \"x\")",
    ] {
        assert_eq!(read.origin(unknown), PathOrigin::unknown(), "{unknown}");
    }
    assert_eq!(read.origin("readdirSync(owned)").anchor, PathAnchor::Temp);
    for unowned in [
        "readdirSync(mixed)",
        "readdirSync(compound)",
        "readdirSync(unset)",
        "readdirSync(exported)",
        "readdirSync(destructured)",
        "readdirSync(pattern)",
    ] {
        assert_eq!(read.origin(unowned), PathOrigin::unknown(), "{unowned}");
    }
    let param = |needle: &str| read.origin(needle).param;
    assert_eq!(param("readdirSync(first)"), None);
    assert_eq!(param("readdirSync(second);"), Some(1));
    assert_eq!(param("readdirSync(rest)"), None);
    assert_eq!(param("readdirSync(second)]"), Some(1));
    let owner = read.source.find("function param(").unwrap() as u32;
    assert_eq!(read.origin("readdirSync(second);").param_owner, Some(owner));
    assert_eq!(read.origin("readdirSync(second)]").param_owner, Some(owner));
    assert_eq!(param("readdirSync(a)"), Some(0));
    assert_eq!(
        read.origin("readdirSync(a)").param_member.as_deref(),
        Some("a")
    );
    assert_eq!(param("readdirSync(b)"), None);
    assert_eq!(param("readdirSync(join(c"), Some(2));
    assert_eq!(read.origin("readdirSync(prefixed").anchor, PathAnchor::Temp);
    assert_eq!(read.origin("readdirSync(climbed"), PathOrigin::unknown());
    assert_eq!(param("readdirSync(dir)"), Some(0));
    assert_eq!(
        read.origin("readdirSync(dir)").param_member.as_deref(),
        Some("dir")
    );
    assert_eq!(param("readdirSync(plain)"), Some(1));
    assert_eq!(read.origin("readdirSync(plain)").param_member, None);
    assert_eq!(param("readdirSync(inner)"), None);
    assert_eq!(read.origin("readdirSync(opts.root)"), PathOrigin::unknown());
    assert_eq!(param("readdirSync(binding.root)"), Some(0));
    assert_eq!(
        read.origin("readdirSync(binding.root)")
            .param_member
            .as_deref(),
        Some("root")
    );
    assert_eq!(param("readdirSync(kept)"), Some(0));
    assert_eq!(
        read.origin("readdirSync(kept)").param_member.as_deref(),
        Some("kept")
    );
    for unresolved in [
        "readdirSync(computedDir)",
        "readdirSync(memberRest)",
        "readdirSync(nestedRest)",
        "readdirSync(arrayFirst)",
        "readdirSync(arrayRest)",
        "readdirSync(nestedMember)",
    ] {
        assert_eq!(
            read.origin(unresolved),
            PathOrigin::unknown(),
            "{unresolved}"
        );
    }
}

#[test]
fn only_owned_or_module_rooted_arguments_of_imported_calls_are_kept() {
    let read = read("origins.mjs");
    let offset = read.source.find("local(\"x\"").unwrap() as u32;
    let paths = &read.provenance().arg_paths[&offset];
    let kept: Vec<(usize, PathAnchor)> = paths
        .iter()
        .map(|(index, origin)| (*index, origin.anchor))
        .collect();
    assert_eq!(
        kept,
        [
            (1, PathAnchor::Temp),
            (3, PathAnchor::Module),
            (4, PathAnchor::Cwd),
            (6, PathAnchor::Temp)
        ]
    );
}

#[test]
fn issue_7137_suffix_choices_merge_and_preserve_stable_lets_only() {
    let read = read_rule_case("issue-7137", "scan.test.ts");
    let provenance = read.provenance();
    let arg = |needle: &str, index: usize| -> PathOrigin {
        let offset = read
            .source
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle}")) as u32;
        provenance.arg_paths[&offset]
            .iter()
            .find(|(i, _)| *i == index)
            .unwrap()
            .1
            .as_ref()
            .clone()
    };

    let merged_target = arg("symlinkSync(join(dirname(sub), \"data\")", 0);
    let merged_dest = arg("symlinkSync(join(dirname(sub), \"data\")", 1);
    assert_eq!(merged_target.atoms().len(), 2);
    assert_eq!(merged_target.atoms()[0].suffix_choice.ordinals, 0b011);
    assert_eq!(merged_target.atoms()[1].suffix_choice.ordinals, 0b100);
    assert_eq!(merged_dest.atoms().len(), 3);
    assert!(merged_target.atoms()[0]
        .suffix_choice
        .same_binding(&merged_dest.atoms()[0].suffix_choice));

    let stable_target = arg("symlinkSync(join(sub, \"data\"), join(sub, \"alias\"))", 0);
    assert_eq!(stable_target.atoms().len(), 2);
    assert_eq!(stable_target.atoms()[0].suffix_choice.ordinals, 0b01);
    assert_eq!(stable_target.atoms()[1].suffix_choice.ordinals, 0b10);

    for conservative in [
        "symlinkSync(join(previous, \"data\")",
        "symlinkSync(join(carried, \"data\")",
        "symlinkSync(join(deferred, \"data\")",
    ] {
        let origin = arg(conservative, 0);
        assert!(
            origin.atoms().iter().all(|a| a.suffix_choice.is_empty()),
            "{conservative}"
        );
    }

    let nested_target = arg("symlinkSync(join(inner, \"data\")", 0);
    assert_eq!(nested_target.atoms().len(), 4);
    assert!(nested_target
        .atoms()
        .iter()
        .enumerate()
        .all(|(i, atom)| atom.suffix_choice.ordinals == (1 << i)));
}

#[test]
fn arguments_that_are_not_paths_share_one_origin_per_file() {
    let read = read("origins.mjs");
    let unknown: Vec<_> = read
        .provenance()
        .arg_unproven
        .values()
        .flatten()
        .map(|(_, origin)| origin)
        .filter(|origin| ***origin == PathOrigin::unknown())
        .collect();
    assert!(unknown.len() > 1, "{unknown:#?}");
    assert!(unknown
        .iter()
        .all(|origin| std::sync::Arc::ptr_eq(origin, unknown[0])));
}
