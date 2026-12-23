use super::matching::{matched, value_of, CalleeSpec};
use super::{CallPropertyRow, StaticCallPropertiesArgs, StaticCallPropertiesReport};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::queries::diagnostics::QueryDiagnostics;
use crate::codebase::queries::file_facts::{for_each_file, named_files};
use anyhow::{ensure, Result};
use std::path::{Path, PathBuf};

/// The validated inputs of one request.
pub struct PreparedStaticCallProperties {
    root: PathBuf,
    files: Vec<PathBuf>,
    callees: Vec<CalleeSpec>,
    argument: usize,
    properties: Vec<String>,
}

impl PreparedStaticCallProperties {
    pub fn new(args: &StaticCallPropertiesArgs, cwd: &Path) -> Result<Self> {
        ensure!(
            !args.callees.is_empty(),
            "callees must contain at least one name"
        );
        ensure!(
            !args.properties.is_empty(),
            "properties must contain at least one name"
        );
        ensure!(
            args.properties.iter().all(|property| !property.is_empty()),
            "properties must not contain an empty string"
        );
        let callees = args
            .callees
            .iter()
            .map(|callee| CalleeSpec::parse(callee))
            .collect::<Result<Vec<_>>>()?;
        let (root, files) = named_files(&args.files, args.root.as_deref(), cwd)?;
        let mut properties = args.properties.clone();
        properties.sort();
        properties.dedup();
        Ok(Self {
            root,
            files,
            callees,
            argument: args.argument,
            properties,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub(super) fn report(&self, facts: &dyn TsFactLookup) -> StaticCallPropertiesReport {
        let mut calls = Vec::new();
        let incomplete = for_each_file(&self.root, &self.files, facts, "Calls", |file, facts| {
            let Some(found) = &facts.static_calls else {
                return false;
            };
            for call in found.iter() {
                let Some((spec, reason)) = matched(&self.callees, call) else {
                    continue;
                };
                for property in &self.properties {
                    let value = match reason {
                        Some(reason) => Err(reason),
                        None => value_of(call, self.argument, property),
                    };
                    calls.push(CallPropertyRow {
                        file: file.to_string(),
                        line: call.line,
                        callee: spec.name.clone(),
                        from: spec.from.clone(),
                        property: property.clone(),
                        reason: value.as_ref().err().copied(),
                        value: value.ok(),
                    });
                }
            }
            true
        });
        StaticCallPropertiesReport {
            calls,
            diagnostics: QueryDiagnostics::from_entries(incomplete),
        }
    }
}
