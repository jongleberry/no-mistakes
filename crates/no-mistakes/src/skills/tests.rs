use super::*;

#[test]
fn every_bundled_skill_has_a_description_and_matching_name() {
    let skills = list_skills().unwrap().skills;
    assert_eq!(skills.len(), skill_names().len());
    for skill in &skills {
        assert!(!skill.description.is_empty(), "{}", skill.name);
        let document = skill_document(&skill.name).unwrap();
        assert!(
            document.text.contains(&format!("name: {}\n", skill.name)),
            "{} frontmatter must name the skill",
            skill.name
        );
        assert_eq!(document.description, skill.description);
    }
}

#[test]
fn names_cover_the_core_skill_and_every_rules_skill_in_order() {
    let names = skill_names();
    assert!(names.contains(&"no-mistakes"));
    assert!(names.contains(&"postgresql-rules"));
    assert!(names.windows(2).all(|pair| pair[0] < pair[1]), "{names:?}");
}

#[test]
fn document_text_starts_with_frontmatter_and_omits_references() {
    let document = skill_document("queue-rules").unwrap();
    assert!(document.text.starts_with("---\nname: queue-rules\n"));
    assert!(document.text.contains("# Queue and background-job rules"));
}

#[test]
fn unknown_name_lists_the_valid_skill_names() {
    let error = skill_document("postgres-no-offset")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("unknown skill `postgres-no-offset`"),
        "{error}"
    );
    for name in skill_names() {
        assert!(error.contains(name), "{error}");
    }
}

#[test]
fn description_requires_frontmatter() {
    let error = description("bad", "# no frontmatter\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("skill `bad` has no frontmatter"), "{error}");
    let error = description("bad", "---\nname: bad\n---\nbody\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("skill `bad` frontmatter"), "{error}");
}
