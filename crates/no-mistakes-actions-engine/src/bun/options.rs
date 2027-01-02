pub(super) fn takes_value(command: &str, flag: &str) -> bool {
    matches!(
        flag,
        "--config" | "-c" | "--env-file" | "--preload" | "-r" | "--define" | "--loader"
    ) || match command {
        "test" => matches!(
            flag,
            "--timeout"
                | "--retry"
                | "--test-name-pattern"
                | "-t"
                | "--reporter"
                | "--coverage-dir"
                | "--coverage-reporter"
                | "--rerun-each"
        ),
        "build" => matches!(
            flag,
            "--target"
                | "--packages"
                | "--outdir"
                | "--outfile"
                | "--format"
                | "--external"
                | "--root"
                | "--public-path"
                | "-e"
                | "--entry-naming"
                | "--asset-naming"
                | "--chunk-naming"
                | "--banner"
                | "--footer"
                | "--conditions"
                | "--env"
                | "--compile-exec-argv"
                | "--bytecode-order"
                | "--compile-jit-policy"
                | "--compile-executable-path"
                | "--asset"
                | "--explain"
                | "--trim-locales"
                | "--aot-harden"
                | "--aot-order"
                | "--bytecode-depth"
                | "--tsconfig-raw"
                | "--abs-paths"
                | "--line-limit"
                | "--legal-comments"
                | "--min-chunk-size"
                | "--allow-unresolved"
                | "--drop-labels"
                | "--css-target"
                | "--windows-icon"
                | "--windows-title"
                | "--windows-publisher"
                | "--windows-version"
                | "--windows-description"
                | "--windows-copyright"
        ),
        "" | "run" => matches!(flag, "--filter" | "--shell"),
        _ => false,
    }
}

pub(super) fn boolean(command: &str, flag: &str) -> bool {
    matches!(
        flag,
        "--smol" | "--watch" | "--hot" | "--silent" | "--bun" | "--no-env-file"
    ) || match command {
        "test" => matches!(
            flag,
            "--coverage"
                | "--bail"
                | "--only"
                | "--todo"
                | "--concurrent"
                | "--randomize"
                | "--update-snapshots"
                | "-u"
                | "--pass-with-no-tests"
        ),
        "build" => build_switch(flag),
        "lint" => matches!(flag, "--fix" | "--quiet" | "--deny-warnings"),
        "fmt" => matches!(flag, "--check" | "--write"),
        "run" => matches!(flag, "--if-present" | "--parallel" | "--sequential"),
        _ => false,
    }
}

// Bun 1.5 also accepts attached values on --disallow-code-generation-from-strings,
// --metafile, --metafile-md, --sourcemap, and --tree-shaking.
fn build_switch(flag: &str) -> bool {
    matches!(
        flag,
        "--allow-overwrite"
            | "--aot"
            | "--aot-allow-code-from-disk"
            | "--aot-huge-heap"
            | "--aot-record-order"
            | "--app"
            | "--bytecode"
            | "--check"
            | "--compile"
            | "--compile-autoload-bunfig"
            | "--compile-autoload-dotenv"
            | "--compile-autoload-package-json"
            | "--compile-autoload-tsconfig"
            | "--compile-in-place"
            | "--compile-inspector"
            | "--css-chunking"
            | "--deprecated-namespace-object-setters"
            | "--development"
            | "--disallow-code-generation-from-strings"
            | "--dts"
            | "--emit-dce-annotations"
            | "--input-sourcemaps"
            | "--keep-names"
            | "--library"
            | "--metafile"
            | "--metafile-md"
            | "--minify"
            | "--minify-identifiers"
            | "--minify-restructure"
            | "--minify-syntax"
            | "--minify-whitespace"
            | "--no-bundle"
            | "--no-clear-screen"
            | "--no-compile-autoload-bunfig"
            | "--no-compile-autoload-dotenv"
            | "--no-compile-autoload-package-json"
            | "--no-compile-autoload-tsconfig"
            | "--no-compile-function-source"
            | "--no-compile-runtime"
            | "--no-module-preload"
            | "--no-optimize-bytecode"
            | "--no-split-require"
            | "--obfuscate"
            | "--production"
            | "--react-compiler"
            | "--react-fast-refresh"
            | "--reject-unresolved"
            | "--runExternalCode"
            | "--sourcemap"
            | "--splitting"
            | "--tree-shaking"
            | "--trim"
            | "--watch"
            | "--windows-hide-console"
    )
}
