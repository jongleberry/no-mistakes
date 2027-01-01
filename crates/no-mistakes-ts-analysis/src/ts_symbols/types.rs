#[derive(Debug, Clone, PartialEq)]
pub enum ExportKind {
    Function,
    Class,
    Const,
    Let,
    Var,
    TypeAlias,
    Interface,
    Enum,
    Default,
    /// Re-export: `export { name } from 'source'` or `export * from 'source'`.
    ReExport {
        source: String,
        /// The imported symbol name in the source module. `"*"` for star re-exports.
        imported: String,
    },
}

/// A top-level exported symbol.
#[derive(Debug, Clone, PartialEq)]
pub struct Export {
    /// The public exported name.
    pub name: String,
    /// The local binding that backs this export, when it differs from `name`.
    pub local: Option<String>,
    pub kind: ExportKind,
    pub line: u32,
    pub is_type_only: bool,
    /// True for CommonJS `require()` / `export import x = require(...)`
    /// re-exports so workspace export conditions resolve with `ImportKind::Require`.
    pub is_require: bool,
}

impl Export {
    /// A function declaration creates a value even when its name is also
    /// imported in the type namespace. It cannot forward that import.
    pub fn separate_from_type_import(&self, symbols: &FileSymbols) -> bool {
        !self.is_type_only
            && !matches!(self.kind, ExportKind::ReExport { .. })
            && symbols
                .functions_beside_type_imports
                .contains(self.local.as_ref().unwrap_or(&self.name))
    }

    pub fn import_kind(&self) -> no_mistakes_ts_facts::extract::ImportKind {
        if self.is_type_only {
            no_mistakes_ts_facts::extract::ImportKind::Type
        } else if self.is_require {
            no_mistakes_ts_facts::extract::ImportKind::Require
        } else {
            no_mistakes_ts_facts::extract::ImportKind::Static
        }
    }
}

/// A named import statement.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedImport {
    /// The module specifier (e.g. `"./foo.mts"`, `"@utils/helpers"`).
    pub source: String,
    /// The name as exported from the source module.
    pub imported: String,
    /// The local binding name (may differ from `imported` when aliased).
    pub local: String,
    pub line: u32,
    pub is_type_only: bool,
    /// True for CommonJS `require()` / `import x = require(...)` bindings so
    /// workspace export conditions resolve with `ImportKind::Require`.
    pub is_require: bool,
}

impl NamedImport {
    pub fn import_kind(&self) -> no_mistakes_ts_facts::extract::ImportKind {
        if self.is_type_only {
            no_mistakes_ts_facts::extract::ImportKind::Type
        } else if self.is_require {
            no_mistakes_ts_facts::extract::ImportKind::Require
        } else {
            no_mistakes_ts_facts::extract::ImportKind::Static
        }
    }
}

/// All top-level exports and named imports extracted from a file.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct FileSymbols {
    pub exports: Vec<Export>,
    pub imports: Vec<NamedImport>,
    pub functions_beside_type_imports: Vec<String>,
    /// True when CommonJS export writes (`Object.assign(module.exports, ...)`,
    /// `Object.defineProperty(exports, ...)`, computed keys, spreads, or nested
    /// assignments) cannot be statically enumerated.
    pub incomplete_cjs_exports: bool,
    /// Forms of `exports`, by index. An absent index is an ordinary export.
    pub export_forms: HashMap<usize, ExportForm>,
    /// How many of the last `exports` are CommonJS exports.
    pub commonjs_exports: usize,
    /// `None` unless the caller asked for them, because they need their own walk.
    pub member_reads: Option<MemberReads>,
}

impl FileSymbols {
    /// Split specifiers emit the local value immediately before the imported type.
    pub fn is_split_type(&self, index: usize) -> bool {
        let ty = &self.exports[index];
        ty.is_type_only && index > 0 && {
            let value = &self.exports[index - 1];
            value.name == ty.name && value.line == ty.line && value.separate_from_type_import(self)
        }
    }

    /// Name-based reports have one row per specifier, even when analysis
    /// needs separate edges for its two namespaces.
    pub fn listed_exports(&self) -> impl Iterator<Item = &Export> {
        self.exports
            .iter()
            .enumerate()
            .filter_map(|(index, export)| (!self.is_split_type(index)).then_some(export))
    }
}

/// Extract top-level exports and named imports from TypeScript/TSX source.
pub fn extract_symbols(source: &str, is_tsx: bool) -> Result<FileSymbols> {
    let sentinel = if is_tsx { "symbols.tsx" } else { "symbols.ts" };
    extract_symbols_at_path(std::path::Path::new(sentinel), source, is_tsx)
}

/// Extract top-level exports and named imports from a file-backed source.
///
/// Callers that know the source file must use this entrypoint so parser
/// observation and diagnostics are attributed to the real path.
pub fn extract_symbols_at_path(
    path: &std::path::Path,
    source: &str,
    is_tsx: bool,
) -> Result<FileSymbols> {
    let allocator = Allocator::default();
    let source_type = if is_tsx {
        SourceType::tsx()
    } else {
        SourceType::ts()
    };
    let ret = no_mistakes_ts_facts::ast::parse_symbols(path, &allocator, source, source_type);
    if ret.fatal_error {
        let error = no_mistakes_ts_facts::syntax_error::describe(source, &ret.diagnostics);
        bail!(no_mistakes_ts_facts::syntax_error::located(
            path.display(),
            &error
        ));
    }

    Ok(extract_symbols_from_program(&ret.program, source))
}

pub fn extract_symbols_from_program(program: &Program<'_>, source: &str) -> FileSymbols {
    extract_planned_symbols(program, source, false)
}

/// Extracts symbols, and with `with_member_reads` also `FileSymbols::member_reads`.
pub fn extract_planned_symbols(
    program: &Program<'_>,
    source: &str,
    with_member_reads: bool,
) -> FileSymbols {
    let mut symbols = FileSymbols::default();
    let local_types = local_types(program);
    let shadowed = collect_shadowed_cjs(program);
    let mut cjs = CjsExportState::default();
    for stmt in &program.body {
        process_statement(
            stmt,
            source,
            &local_types,
            &shadowed,
            &mut cjs,
            &mut symbols,
        );
    }
    if !cjs.overwritten && source.contains("exports") {
        scan_nested_incomplete_cjs(program, &shadowed, &mut cjs);
    }
    symbols.functions_beside_type_imports = local_types.functions;
    symbols.export_forms = export_forms(program, &symbols, &cjs);
    symbols.member_reads =
        with_member_reads.then(|| member_reads(program, source, &symbols.imports, &shadowed));
    symbols.commonjs_exports = cjs.exports.len();
    symbols.exports.extend(cjs.exports);
    symbols.incomplete_cjs_exports = cjs.incomplete;
    symbols
}
