impl<'a> ImportResolver<'a> {
    pub fn new_with_mode(tsconfig: &'a TsConfig, mode: Option<&str>) -> Self {
        let mut resolver = Self::new(tsconfig);
        resolver.bundler = mode.is_some_and(|m| m.eq_ignore_ascii_case("bundler"));
        resolver.set_module_resolution(mode);
        resolver
    }

    fn set_module_resolution(&mut self, mode: Option<&str>) {
        self.module_resolution =
            crate::workspace_resolution::TypeScriptResolutionMode::from_config(mode);
    }
}
