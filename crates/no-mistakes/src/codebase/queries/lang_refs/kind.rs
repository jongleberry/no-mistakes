use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Frontend {
    Python,
    Go,
    Rust,
    Ruby,
    Php,
    Java,
    Kotlin,
    Elixir,
    Dart,
    Swift,
    Dotnet,
}

impl Frontend {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Python => "python",
            Self::Go => "go",
            Self::Rust => "rust",
            Self::Ruby => "rails",
            Self::Php => "php",
            Self::Java => "java",
            Self::Kotlin => "kotlin",
            Self::Elixir => "elixir",
            Self::Dart => "dart",
            Self::Swift => "swift",
            Self::Dotnet => "dotnet",
        }
    }

    pub(super) fn ref_edge_label(self) -> &'static str {
        match self {
            Self::Rust => "rust-use",
            Self::Swift => "swift-ref",
            Self::Dotnet => "dotnet-ref",
            Self::Python => "python-ref",
            Self::Go => "go-ref",
            Self::Ruby => "ruby-ref",
            Self::Php => "php-use",
            Self::Java => "java-ref",
            Self::Kotlin => "kotlin-ref",
            Self::Elixir => "elixir-ref",
            Self::Dart => "dart-ref",
        }
    }

    pub(super) fn supports_signature_impact(self) -> bool {
        matches!(self, Self::Rust | Self::Swift | Self::Dotnet)
    }
}

pub(super) fn frontend(path: &Path) -> Option<Frontend> {
    if path.file_name().and_then(|name| name.to_str()) == Some("Package.swift") {
        return None;
    }
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("py") => Some(Frontend::Python),
        Some("go") => Some(Frontend::Go),
        Some("rs") => Some(Frontend::Rust),
        Some("rb") => Some(Frontend::Ruby),
        Some("php") => Some(Frontend::Php),
        Some("java") => Some(Frontend::Java),
        Some("kt") => Some(Frontend::Kotlin),
        Some("ex" | "exs") => Some(Frontend::Elixir),
        Some("dart") => Some(Frontend::Dart),
        Some("swift") => Some(Frontend::Swift),
        Some("cs") => Some(Frontend::Dotnet),
        _ => None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests {
    use super::Frontend;

    #[test]
    fn every_frontend_label_is_stable() {
        let cases = [
            (Frontend::Python, "python", "python-ref"),
            (Frontend::Go, "go", "go-ref"),
            (Frontend::Rust, "rust", "rust-use"),
            (Frontend::Ruby, "rails", "ruby-ref"),
            (Frontend::Php, "php", "php-use"),
            (Frontend::Java, "java", "java-ref"),
            (Frontend::Kotlin, "kotlin", "kotlin-ref"),
            (Frontend::Elixir, "elixir", "elixir-ref"),
            (Frontend::Dart, "dart", "dart-ref"),
            (Frontend::Swift, "swift", "swift-ref"),
            (Frontend::Dotnet, "dotnet", "dotnet-ref"),
        ];
        for (frontend, label, edge) in cases {
            assert_eq!(frontend.label(), label);
            assert_eq!(frontend.ref_edge_label(), edge);
        }
    }

    #[test]
    fn package_swift_manifest_is_not_a_swift_source() {
        assert!(super::frontend(std::path::Path::new("Package.swift")).is_none());
        assert!(super::frontend(std::path::Path::new("Sources/App/Greeter.swift")).is_some());
    }
}
