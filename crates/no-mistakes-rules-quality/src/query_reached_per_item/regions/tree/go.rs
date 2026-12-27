use super::{children, text, Context, Node, Walker};
use crate::query_reached_per_item::regions::Target;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Imports<'s> {
    packages: HashMap<&'s str, &'s str>,
    dot: bool,
}

impl<'s> Imports<'s> {
    pub(super) fn collect(root: Node<'_>, source: &'s str) -> Self {
        let mut imports = Self::default();
        for declaration in children(root).filter(|child| child.kind() == "import_declaration") {
            for child in children(declaration) {
                if child.kind() == "import_spec_list" {
                    for spec in children(child) {
                        imports.add(spec, source);
                    }
                } else {
                    imports.add(child, source);
                }
            }
        }
        imports
    }

    fn add(&mut self, spec: Node<'_>, source: &'s str) {
        let Some(path) = spec.child_by_field_name("path") else {
            return;
        };
        let path = text(path, source).trim_matches(['"', '`']);
        let name = spec.child_by_field_name("name").map_or_else(
            || match path {
                "math/rand/v2" => "rand",
                _ => path.rsplit('/').next().unwrap_or(path),
            },
            |name| text(name, source),
        );
        match name {
            "." => self.dot = true,
            "_" => {}
            _ => {
                self.packages.insert(name, path);
            }
        }
    }
}

impl Walker<'_> {
    pub(super) fn predeclared(&self, name: &str, context: Context) -> bool {
        matches!(
            name,
            "append"
                | "cap"
                | "clear"
                | "close"
                | "complex"
                | "copy"
                | "delete"
                | "imag"
                | "len"
                | "make"
                | "max"
                | "min"
                | "new"
                | "panic"
                | "print"
                | "println"
                | "real"
                | "recover"
        ) && !self.go_imports.dot
            && !self.go_imports.packages.contains_key(name)
            && !self.function_values.contains(name)
            && !self.could_shadow(name, context)
    }

    pub(super) fn package_call(&self, callee: &str, context: Context) -> Option<Target> {
        let (root, export) = callee.split_once('.')?;
        let path = *self.go_imports.packages.get(root)?;
        if export.contains('.') || self.could_shadow(root, context) || !pure_package(path, export) {
            return None;
        }
        Some(Target {
            name: format!("{path}.{export}"),
            clean: true,
        })
    }
}

// Only classify packages by their actual import path. I/O packages and
// unknown dependencies continue to require proof, including aliased imports.
fn pure_package(path: &str, export: &str) -> bool {
    // Callback-taking APIs can dispatch through imported function values
    // even when no local closure appears in the argument list.
    if matches!(
        (path, export),
        (
            "sort",
            "Slice" | "SliceStable" | "SliceIsSorted" | "Search" | "Find"
        ) | (
            "strings" | "bytes",
            "Map"
                | "IndexFunc"
                | "LastIndexFunc"
                | "FieldsFunc"
                | "FieldsFuncSeq"
                | "TrimFunc"
                | "TrimLeftFunc"
                | "TrimRightFunc"
        ) | (
            "slices",
            "BinarySearchFunc"
                | "CompareFunc"
                | "CompactFunc"
                | "ContainsFunc"
                | "DeleteFunc"
                | "EqualFunc"
                | "IndexFunc"
                | "IsSortedFunc"
                | "MaxFunc"
                | "MinFunc"
                | "SortFunc"
                | "SortStableFunc"
                | "SortedFunc"
                | "SortedStableFunc"
        ) | ("maps", "DeleteFunc" | "EqualFunc")
            | ("time" | "context", "AfterFunc")
    ) {
        return false;
    }
    if path == "encoding/json" {
        return matches!(export, "Compact" | "HTMLEscape" | "Indent" | "Valid");
    }
    if path == "fmt" {
        return matches!(
            export,
            "Sprint"
                | "Sprintf"
                | "Sprintln"
                | "Errorf"
                | "Append"
                | "Appendf"
                | "Appendln"
                | "Sscan"
                | "Sscanf"
                | "Sscanln"
        );
    }
    matches!(
        path,
        "bytes"
            | "cmp"
            | "context"
            | "container/heap"
            | "container/list"
            | "container/ring"
            | "crypto/md5"
            | "crypto/sha1"
            | "crypto/sha256"
            | "crypto/sha512"
            | "encoding/ascii85"
            | "encoding/base32"
            | "encoding/base64"
            | "encoding/hex"
            | "errors"
            | "hash/crc32"
            | "hash/crc64"
            | "hash/fnv"
            | "html"
            | "image/color"
            | "index/suffixarray"
            | "iter"
            | "maps"
            | "math"
            | "math/big"
            | "math/bits"
            | "math/cmplx"
            | "math/rand"
            | "math/rand/v2"
            | "net/netip"
            | "net/url"
            | "path"
            | "reflect"
            | "regexp"
            | "regexp/syntax"
            | "slices"
            | "sort"
            | "strconv"
            | "strings"
            | "sync"
            | "sync/atomic"
            | "time"
            | "unicode"
            | "unicode/utf16"
            | "unicode/utf8"
    )
}
