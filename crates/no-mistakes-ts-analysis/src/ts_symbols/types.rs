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
        let detail = ret
            .diagnostics
            .first()
            .map(|err| format!("{err:?}"))
            .unwrap_or("unknown error (parser panicked)".to_string());
        bail!("failed to parse TypeScript source: {detail}");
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
    let local_type_names = local_type_declaration_names(program);
    let shadowed = collect_shadowed_cjs(program);
    let mut cjs = CjsExportState::default();
    for stmt in &program.body {
        process_statement(
            stmt,
            source,
            &local_type_names,
            &shadowed,
            &mut cjs,
            &mut symbols,
        );
    }
    if !cjs.overwritten && source.contains("exports") {
        scan_nested_incomplete_cjs(program, &shadowed, &mut cjs);
    }
    symbols.export_forms = export_forms(program, &symbols, &cjs);
    symbols.member_reads =
        with_member_reads.then(|| member_reads(program, source, &symbols.imports, &shadowed));
    symbols.commonjs_exports = cjs.exports.len();
    symbols.exports.extend(cjs.exports);
    symbols.incomplete_cjs_exports = cjs.incomplete;
    symbols
}

fn local_type_declaration_names(program: &Program<'_>) -> HashSet<String> {
    program
        .body
        .iter()
        .filter_map(|stmt| match stmt {
            Statement::TSTypeAliasDeclaration(decl) => Some(decl.id.name.as_str().to_string()),
            Statement::TSInterfaceDeclaration(decl) => Some(decl.id.name.as_str().to_string()),
            _ => None,
        })
        .collect()
}
