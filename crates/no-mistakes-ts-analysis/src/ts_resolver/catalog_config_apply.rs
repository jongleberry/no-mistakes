impl EffectiveConfig {
    #[inline(never)]
    #[doc(hidden)]
    pub fn apply_own(
        &mut self,
        value: &serde_json::Value,
        path: &Path,
        dir: &Path,
        resolve_reference: &dyn Fn(&str) -> Result<PathBuf, String>,
    ) -> Result<(), String> {
        self.emit.read(value);
        let compiler = value
            .get("compilerOptions")
            .and_then(serde_json::Value::as_object);
        if let Some(compiler) = compiler {
            self.apply_compiler_options(compiler, path, dir)?;
        } else if value.get("compilerOptions").is_some() {
            return Err(format!(
                "{} compilerOptions must be an object",
                path.display()
            ));
        }
        if let Some(files) = value.get("files") {
            self.files = Some(
                string_list(files, path, "files")?
                    .into_iter()
                    .map(|file| resolve_config_path(&file, dir, &self.config_dir))
                    .collect(),
            );
        }
        if let Some(includes) = value.get("include") {
            self.includes = Some(patterns(includes, path, "include", dir, &self.config_dir)?);
        }
        if let Some(excludes) = value.get("exclude") {
            self.excludes = Some(patterns(excludes, path, "exclude", dir, &self.config_dir)?);
        }
        if let Some(references) = value.get("references") {
            self.references = reference_values(references, path)?
                .into_iter()
                .map(|reference| resolve_reference(&reference))
                .collect::<Result<Vec<_>, _>>()?;
        }
        Ok(())
    }

    fn apply_compiler_options(
        &mut self,
        compiler: &serde_json::Map<String, serde_json::Value>,
        path: &Path,
        dir: &Path,
    ) -> Result<(), String> {
        if let Some(suffixes) = compiler.get("moduleSuffixes") {
            self.module_suffixes = Some(parse_module_suffixes(suffixes, path)?);
        }
        if let Some(conditions) = compiler.get("customConditions") {
            self.custom_conditions_shadowed = false;
            self.custom_conditions = Some(parse_custom_conditions(conditions));
        }
        if let Some(paths) = compiler.get("paths") {
            self.paths = Some((parse_paths(paths, &self.config_dir)?, dir.to_path_buf()));
        }
        if let Some(base_url) = compiler.get("baseUrl") {
            self.base_url = Some(config_relative_path(
                base_url,
                dir,
                &self.config_dir,
                "compilerOptions.baseUrl",
            )?);
        }
        if let Some(allow_js) = compiler.get("allowJs") {
            let Some(parsed) = allow_js.as_bool() else {
                return Err(format!(
                    "{} compilerOptions.allowJs must be a boolean",
                    path.display()
                ));
            };
            self.allow_js = Some(parsed);
        }
        if let Some(out_dir) = compiler.get("outDir") {
            self.out_dir = Some(config_relative_path(
                out_dir,
                dir,
                &self.config_dir,
                "compilerOptions.outDir",
            )?);
        }
        if let Some(root_dir) = compiler.get("rootDir") {
            self.root_dir = Some(
                config_relative_path(root_dir, dir, &self.config_dir, "compilerOptions.rootDir")
                    .ok(),
            );
        }
        if let Some(composite) = compiler.get("composite") {
            self.composite = composite.as_bool();
        }
        if let Some(no_emit) = compiler.get("noEmit") {
            self.no_emit = Some(no_emit.as_bool().unwrap_or(false));
        }
        if let Some(decl_only) = compiler.get("emitDeclarationOnly") {
            self.emit_declaration_only = Some(decl_only.as_bool().unwrap_or(false));
        }
        if let Some(jsx) = compiler.get("jsx") {
            self.jsx_preserve = Some(
                jsx.as_str()
                    .is_some_and(|mode| mode.eq_ignore_ascii_case("preserve")),
            );
        }
        if let Some(resolution) = compiler.get("moduleResolution") {
            self.module_resolution = match resolution {
                serde_json::Value::Null => Some(None),
                serde_json::Value::String(parsed) => Some(Some(parsed.to_ascii_lowercase())),
                _ => {
                    return Err(format!(
                        "{} compilerOptions.moduleResolution must be a string or null",
                        path.display()
                    ));
                }
            };
        }
        if let Some(module) = compiler.get("module") {
            self.module_shadowed = false;
            self.module = match module {
                serde_json::Value::Null => Some(None),
                serde_json::Value::String(parsed) => Some(Some(parsed.to_ascii_lowercase())),
                _ => {
                    return Err(format!(
                        "{} compilerOptions.module must be a string or null",
                        path.display()
                    ));
                }
            };
        }
        if let Some(json) = compiler.get("resolveJsonModule") {
            self.json_shadowed = false;
            self.resolve_json = Some(json.as_bool());
        }
        if let Some(verbatim) = compiler.get("verbatimModuleSyntax") {
            self.verbatim_module_syntax = Some(parse_optional_bool(verbatim, path, "verbatimModuleSyntax")?);
        }
        if let Some(types) = compiler.get("types") {
            self.type_options.types = parse_types_option(types);
        }
        if let Some(type_roots) = compiler.get("typeRoots") {
            self.type_options.type_roots = parse_type_roots_option(type_roots, dir, &self.config_dir);
        }
        if let Some(detection) = compiler.get("moduleDetection") {
            self.type_options.module_detection_force = parse_module_detection_force(detection);
        }
        Ok(())
    }
}

fn parse_optional_bool(value: &serde_json::Value, path: &Path, name: &str) -> Result<bool, String> {
    match value {
        serde_json::Value::Null => Ok(false),
        serde_json::Value::Bool(parsed) => Ok(*parsed),
        _ => Err(format!("{} compilerOptions.{name} must be a boolean", path.display())),
    }
}
