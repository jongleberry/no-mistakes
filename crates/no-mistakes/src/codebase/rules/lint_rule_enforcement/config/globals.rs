use super::{Level, StaticConfig};
use crate::codebase::rules::lint_rule_enforcement::Linter;
use std::collections::BTreeSet;

impl StaticConfig {
    pub(super) fn global_shortfall(&self, file: &str, rule: &str) -> Option<Level> {
        let mut seen = BTreeSet::new();
        for layer in self
            .levels
            .iter()
            .rev()
            .filter(|layer| layer.matches(file, false))
        {
            for (name, value) in &layer.globals {
                if seen.insert(name) && value == "off" && depends_on(self.kind, rule, name) {
                    return Some(Level::DisabledGlobal(name.clone()));
                }
            }
        }
        None
    }
}

fn depends_on(kind: Option<Linter>, rule: &str, name: &str) -> bool {
    match rule {
        "no-eval" => matches!(name, "eval" | "globalThis" | "window" | "global"),
        "prefer-object-spread" => name == "Object",
        // Oxlint checks these constructs even without a global binding.
        "no-new-func" => kind.is_some() && name == "Function",
        "no-extend-native" => kind.is_some() && native(name),
        // Legacy scripts share the global scope. Flat modules and CommonJS
        // files have their own top-level scope.
        "no-redeclare" => matches!(kind, Some(Linter::Legacy)),
        _ => false,
    }
}

// ESLint's no-extend-native selects capitalized ECMAScript globals.
// A user-defined global such as Widget is not a native prototype.
fn native(name: &str) -> bool {
    matches!(
        name,
        "AggregateError"
            | "Array"
            | "ArrayBuffer"
            | "AsyncDisposableStack"
            | "Atomics"
            | "BigInt"
            | "BigInt64Array"
            | "BigUint64Array"
            | "Boolean"
            | "DataView"
            | "Date"
            | "DisposableStack"
            | "Error"
            | "EvalError"
            | "FinalizationRegistry"
            | "Float16Array"
            | "Float32Array"
            | "Float64Array"
            | "Function"
            | "Infinity"
            | "Int16Array"
            | "Int32Array"
            | "Int8Array"
            | "Intl"
            | "Iterator"
            | "JSON"
            | "Map"
            | "Math"
            | "NaN"
            | "Number"
            | "Object"
            | "Promise"
            | "Proxy"
            | "RangeError"
            | "ReferenceError"
            | "Reflect"
            | "RegExp"
            | "Set"
            | "SharedArrayBuffer"
            | "String"
            | "SuppressedError"
            | "Symbol"
            | "SyntaxError"
            | "Temporal"
            | "TypeError"
            | "URIError"
            | "Uint16Array"
            | "Uint32Array"
            | "Uint8Array"
            | "Uint8ClampedArray"
            | "WeakMap"
            | "WeakRef"
            | "WeakSet"
    )
}
