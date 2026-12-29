impl ImportResolver<'_> {
    fn set_module_resolution(&mut self, mode: Option<&str>) {
        self.module_resolution =
            crate::workspace_resolution::TypeScriptResolutionMode::from_config(mode);
    }
}
