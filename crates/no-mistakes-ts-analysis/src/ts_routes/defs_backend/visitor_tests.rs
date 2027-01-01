use super::*;

fn routes(fixture: &str, register_object: &str) -> Vec<(String, u32)> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/ast-snippets/ts-routes/fixture")
        .join(fixture);
    let source = std::fs::read_to_string(path).expect("route fixture source must be readable");
    extract_backend_routes(&source, register_object)
}

fn expected(routes: &[(&str, u32)]) -> Vec<(String, u32)> {
    routes
        .iter()
        .map(|(pattern, line)| (pattern.to_string(), *line))
        .collect()
}

#[test]
fn registrations_are_found_inside_every_form_and_settings_reads_are_not() {
    assert_eq!(
        routes("backend-walk-forms.ts", "app"),
        expected(&[
            ("/if", 4),
            ("/try", 7),
            ("/catch", 9),
            ("/finally", 11),
            ("/switch", 15),
            ("/for-of", 17),
            ("/while", 18),
            ("/do", 19),
            ("/class-field", 23),
            ("/class-method", 25),
            ("/callback-argument", 30),
            ("/exported-arrow", 34),
            ("/return", 35),
            ("/default-function", 39),
            ("/await", 43),
            ("/new-promise", 44),
            ("*", 47),
            ("/bare", 48),
            ("env", 49),
        ])
    );
    assert_eq!(
        routes("backend-walk-forms.ts", "Bun"),
        expected(&[("/api/const", 58)])
    );
}

#[test]
fn a_binding_of_any_scope_shadows_the_register_object_only_inside_it() {
    assert_eq!(
        routes("backend-walk-forms-shadowed.ts", "app"),
        expected(&[("/after-scopes", 45)])
    );
}

#[test]
fn a_shadowed_const_key_or_bun_object_gives_no_bun_route() {
    assert_eq!(routes("backend-walk-forms-bun-shadowed.ts", "Bun"), []);
}

#[test]
fn express_parameters_keep_only_registrations_on_the_proven_binding() {
    let source = include_str!(
        "../../../../../test-cases/codebase-analysis/express-parameters/fixture/routes.ts"
    );
    assert_eq!(
        extract_backend_routes(source, "app"),
        expected(&[("/catalog/items", 4), ("/catalog/orders", 25)])
    );
}
