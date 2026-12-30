use super::*;

#[test]
fn zeitwerk_rel_underscores_nested_constants() {
    assert_eq!(zeitwerk_rel("UsersController"), "users_controller");
    assert_eq!(zeitwerk_rel("Admin::User"), "admin/user");
}

#[test]
fn underscore_splits_camel_case() {
    assert_eq!(underscore("WelcomeJob"), "welcome_job");
    assert_eq!(underscore("APIClient"), "api_client");
    assert_eq!(underscore("SSLError"), "ssl_error");
    assert_eq!(underscore("V2API"), "v2_api");
    assert_eq!(underscore("HTTP2XXError"), "http2_xx_error");
    assert_eq!(underscore("API_Client"), "api_client");
    assert_eq!(zeitwerk_rel("V2API::XMLParser"), "v2_api/xml_parser");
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
