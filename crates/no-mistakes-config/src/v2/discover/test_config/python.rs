use super::{field_error, ConfigPath, NoMistakesConfig, Result};

pub(super) fn validate(config: &NoMistakesConfig) -> Result<()> {
    let python = &config.tests.python;
    let field = ConfigPath::default().key("tests").key("python");
    if !matches!(
        python.runner.as_deref(),
        None | Some("pytest" | "unittest" | "django")
    ) {
        return Err(field_error(
            field.key("runner"),
            "tests.python.runner must be pytest, unittest or django".into(),
        ));
    }
    if python.runner.as_deref() == Some("django")
        && !python.settings_module.as_deref().is_some_and(|name| {
            name.split('.').all(|part| {
                let mut chars = part.chars();
                chars
                    .next()
                    .is_some_and(|ch| ch == '_' || ch.is_alphabetic())
                    && chars.all(|ch| ch == '_' || ch.is_alphanumeric())
            })
        })
    {
        return Err(field_error(field.key("settingsModule"), "tests.python.settingsModule must name a dotted settings module when tests.python.runner is django".into()));
    }
    Ok(())
}
