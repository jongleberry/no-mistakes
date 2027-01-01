use super::*;

#[test]
fn zeitwerk_rel_underscores_nested_constants() {
    assert_eq!(zeitwerk_rel("UsersController"), "users_controller");
    assert_eq!(zeitwerk_rel("Admin::User"), "admin/user");
}

#[test]
fn underscore_splits_camel_case() {
    assert_eq!(zeitwerk_rel("WelcomeJob"), "welcome_job");
    assert_eq!(zeitwerk_rel("APIClient"), "api_client");
    assert_eq!(zeitwerk_rel("SSLError"), "ssl_error");
    assert_eq!(zeitwerk_rel("V2API"), "v2_api");
    assert_eq!(zeitwerk_rel("HTTP2XXError"), "http2_xx_error");
    assert_eq!(zeitwerk_rel("API_Client"), "api_client");
    assert_eq!(zeitwerk_rel("V2API::XMLParser"), "v2_api/xml_parser");
}

#[test]
fn accented_letters_split_words_only_for_zeitwerk() {
    assert_eq!(zeitwerk_rel("CaféService"), "café_service");
    assert_eq!(zeitwerk_rel("MenuÉtoile"), "menu_étoile");
    assert_eq!(autoload_rel("Shop::CaféService"), "shop/caféservice");
    assert_eq!(autoload_rel("Shop::RateTable"), "shop/rate_table");
}

#[test]
fn autoload_paths_start_below_each_app_directory() {
    assert_eq!(app_relative("app/models/admin/user"), Some("admin/user"));
    assert_eq!(app_relative("app/services/user"), Some("user"));
    assert_eq!(
        app_relative("app/controllers/concerns/admin/logging"),
        Some("admin/logging")
    );
    assert_eq!(app_relative("lib/app/models/user"), None);
    assert_eq!(app_relative("app/user"), None);
}
