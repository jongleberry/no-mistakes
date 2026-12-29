struct EmitLayout {
    root_dir: PathBuf,
    real_root_dir: PathBuf,
    out_dir: PathBuf,
    jsx_preserve: bool,
}

impl EffectiveConfig {
    fn emit_layout(&self) -> Option<EmitLayout> {
        if self.no_emit == Some(true) || self.emit_declaration_only == Some(true) {
            return None;
        }
        let root_dir = self.root_dir.clone().flatten()?;
        let out_dir = self.out_dir.clone()?;
        let real_root_dir = real_path(&root_dir).unwrap_or_else(|| root_dir.clone());
        Some(EmitLayout { root_dir, real_root_dir, out_dir, jsx_preserve: self.jsx_preserve.unwrap_or(false) })
    }
}

impl TsConfigCatalog {
    /// True when at least one config in this catalog declares both `rootDir`
    /// and `outDir` without `noEmit` or `emitDeclarationOnly`.
    #[doc(hidden)]
    pub fn has_emit_layouts(&self) -> bool {
        self.has_emit_layouts
    }

    /// Return the first emitted JS output path for `source`, or `None` when
    /// no owning emitting tsconfig maps it to a distinct output file.
    #[doc(hidden)]
    pub fn emitted_output_for(&self, source: &Path) -> Option<PathBuf> {
        self.emitted_outputs_for(source).into_iter().next()
    }

    /// Return all emitted JS output paths for `source` across owning emitting
    /// tsconfigs (including contested configs at the same directory depth).
    #[doc(hidden)]
    pub fn emitted_outputs_for(&self, source: &Path) -> Vec<PathBuf> {
        if !self.has_emit_layouts {
            return Vec::new();
        }
        let source = normalize_path(source);
        self.emitted_outputs_for_normalized(&source)
    }

    fn emitted_outputs_for_normalized(&self, source: &Path) -> Vec<PathBuf> {
        let mut outputs = Vec::new();
        for index in self.emit_owner_candidates(source) {
            let config = &self.configs[index];
            let Some(layout) = config.emit_layout.as_ref() else { continue; };
            if !config.owns_source(source) { continue; }
            let Some(out_ext) = emitted_output_extension(source, layout.jsx_preserve) else { continue; };
            let Ok(relative) = source
                .strip_prefix(&layout.root_dir)
                .or_else(|_| source.strip_prefix(&layout.real_root_dir))
            else {
                continue;
            };
            let emitted = normalize_path(&layout.out_dir.join(relative).with_extension(out_ext));
            if emitted != source {
                outputs.push(emitted);
            }
        }
        outputs.sort();
        outputs.dedup();
        outputs
    }

    fn emit_lookup_path(&self, source: &Path) -> PathBuf {
        for config in &self.configs {
            if config.matcher.dir != config.matcher.real_dir {
                if let Ok(relative) = source.strip_prefix(&config.matcher.dir) {
                    return config.matcher.real_dir.join(relative);
                }
            }
        }
        source.to_path_buf()
    }

    fn emit_owner_candidates(&self, source: &Path) -> Vec<usize> {
        if self.forced {
            return (!self.configs.is_empty()).then_some(0).into_iter().collect();
        }
        let lookup = self.emit_lookup_path(source);
        let applicable = self.applicable_configs(&lookup);
        let deepest = applicable
            .iter()
            .map(|(_, config)| config.matcher.ownership_depth())
            .max();
        if let Some(deepest) = deepest {
            let candidates = applicable
                .iter()
                .filter(|(_, config)| config.matcher.ownership_depth() == deepest)
                .map(|(index, _)| *index)
                .collect::<Vec<_>>();
            let candidates = self.prefer_rooted(candidates);
            if candidates.len() == 1 {
                let idx = candidates[0];
                let depth = self.configs[idx].matcher.ownership_depth();
                if !self.blocked_by_broken_boundary(&lookup, depth) {
                    return candidates;
                }
                if !self.covering_ownership {
                    return Vec::new();
                }
            } else if candidates.len() > 1 {
                let emitting: Vec<usize> = candidates
                    .into_iter()
                    .filter(|index| {
                        let config = &self.configs[*index];
                        config.emit_layout.is_some()
                            && !self.blocked_by_broken_boundary(
                                &lookup,
                                config.matcher.ownership_depth(),
                            )
                            && config.owns_source(source)
                    })
                    .collect();
                if !emitting.is_empty() {
                    return emitting;
                }
            }
        }
        self.nearest_fallback(&lookup, &|_, _| {})
            .filter(|index| self.configs[*index].emit_layout.is_some())
            .into_iter()
            .collect()
    }

    /// Collect sorted, deduplicated `(source, emitted_output)` pairs for all
    /// `sources` that map to emitted JS outputs.
    #[doc(hidden)]
    pub fn emitted_outputs(&self, sources: &[PathBuf]) -> Vec<(PathBuf, PathBuf)> {
        if !self.has_emit_layouts {
            return Vec::new();
        }
        let roots: Vec<(&Path, &Path)> = self
            .configs
            .iter()
            .filter_map(|config| {
                config
                    .emit_layout
                    .as_ref()
                    .map(|l| (l.root_dir.as_path(), l.real_root_dir.as_path()))
            })
            .collect();
        let map_one = |raw: &PathBuf| -> Vec<(PathBuf, PathBuf)> {
            let source = normalize_path(raw);
            if emitted_output_extension(&source, false).is_none()
                || !roots
                    .iter()
                    .any(|(r, rr)| source.starts_with(r) || source.starts_with(rr))
            {
                return Vec::new();
            }
            self.emitted_outputs_for_normalized(&source)
                .into_iter()
                .map(|emitted| (source.clone(), emitted))
                .collect()
        };
        let mut pairs: Vec<(PathBuf, PathBuf)> = if sources.len() >= 256 {
            use rayon::prelude::*;
            sources.par_iter().flat_map(map_one).collect()
        } else {
            sources.iter().flat_map(map_one).collect()
        };
        pairs.sort();
        pairs.dedup();
        pairs
    }
}

fn emitted_output_extension(source: &Path, jsx_preserve: bool) -> Option<&'static str> {
    let name = source.file_name()?.to_str()?.to_ascii_lowercase();
    if name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts") {
        return None;
    }
    let ext = source.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "ts" | "js" => Some("js"),
        "mts" | "mjs" => Some("mjs"),
        "cts" | "cjs" => Some("cjs"),
        "tsx" | "jsx" => Some(if jsx_preserve { "jsx" } else { "js" }),
        _ => None,
    }
}

#[cfg(test)]
#[path = "catalog_emit_tests.rs"]
mod catalog_emit_tests;
