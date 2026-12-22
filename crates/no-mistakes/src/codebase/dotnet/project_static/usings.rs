use super::regexes::{static_item_regex, xml_tag, xml_tag_last};
use roxmltree::Document;
use std::collections::BTreeSet;

const NET_SDK_USINGS: &[&str] = &[
    "System",
    "System.Collections.Generic",
    "System.IO",
    "System.Linq",
    "System.Net.Http",
    "System.Threading",
    "System.Threading.Tasks",
];

const WORKER_SDK_EXTRA_USINGS: &[&str] = &[
    "Microsoft.Extensions.Configuration",
    "Microsoft.Extensions.DependencyInjection",
    "Microsoft.Extensions.Hosting",
    "Microsoft.Extensions.Logging",
];

const WEB_SDK_EXTRA_USINGS: &[&str] = &[
    "System.Net.Http.Json",
    "Microsoft.AspNetCore.Builder",
    "Microsoft.AspNetCore.Hosting",
    "Microsoft.AspNetCore.Http",
    "Microsoft.AspNetCore.Routing",
    "Microsoft.Extensions.Configuration",
    "Microsoft.Extensions.DependencyInjection",
    "Microsoft.Extensions.Hosting",
    "Microsoft.Extensions.Logging",
];

pub(super) fn is_sdk_project(source: &str) -> bool {
    static_item_regex("Project", "Sdk").is_match(source)
        || static_item_regex("Sdk", "Name").is_match(source)
        || static_item_regex("Import", "Sdk").is_match(source)
}

pub(super) fn directory_build_import_enabled(source: &str, tag: &str) -> bool {
    is_sdk_project(source)
        && xml_tag_last(source, tag).is_none_or(|value| !value.eq_ignore_ascii_case("false"))
}

pub(super) fn is_test_project(source: &str, package_references: &BTreeSet<String>) -> bool {
    let tag_true =
        |tag| xml_tag(source, tag).is_some_and(|value| value.eq_ignore_ascii_case("true"));
    if tag_true("IsTestProject")
        || tag_true("EnableMSTestRunner")
        || tag_true("EnableNUnitRunner")
        || tag_true("UseMicrosoftTestingPlatformRunner")
        || tag_true("TestingPlatformDotnetTestSupport")
        || has_mstest_sdk(source)
    {
        return true;
    }
    package_references.iter().any(|pkg| {
        let lower = pkg.to_ascii_lowercase();
        lower == "microsoft.net.test.sdk"
            || lower == "microsoft.testing.platform"
            || lower.starts_with("microsoft.testing.platform.")
            || lower == "xunit"
            || lower.starts_with("xunit.")
    }) || source.contains("xunit")
        || source.contains("Microsoft.NET.Test.Sdk")
}

fn has_mstest_sdk(source: &str) -> bool {
    let matches = |value: &str| {
        let lower = value.to_ascii_lowercase();
        lower == "mstest.sdk" || lower.starts_with("mstest.sdk/")
    };
    for (element, attr) in [("Project", "Sdk"), ("Sdk", "Name"), ("Import", "Sdk")] {
        if static_item_regex(element, attr)
            .captures_iter(source)
            .filter_map(|cap| cap.get(1))
            .flat_map(|m| m.as_str().split(';'))
            .any(|sdk| matches(sdk.trim()))
        {
            return true;
        }
    }
    false
}

pub(super) fn static_usings(xml: &str, source: &str) -> BTreeSet<String> {
    let mut usings = BTreeSet::new();
    let implicit_enabled = xml_tag_last(source, "ImplicitUsings")
        .is_some_and(|v| v.eq_ignore_ascii_case("enable") || v.eq_ignore_ascii_case("true"));
    if implicit_enabled {
        add_sdk_implicit_usings(source, &mut usings);
    }
    let Ok(doc) = Document::parse(xml) else {
        return usings;
    };
    if doc.root_element().tag_name().name() != "Project" {
        return usings;
    }
    for group in doc
        .root_element()
        .children()
        .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("ItemGroup"))
    {
        if has_attr(&group, "Condition") {
            continue;
        }
        for item in group
            .children()
            .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("Using"))
        {
            if has_attr(&item, "Condition") {
                continue;
            }
            if let Some(include) = attr_value(&item, "Include") {
                for name in split_msbuild_list(include) {
                    usings.insert(name);
                }
            }
            if let Some(remove) = attr_value(&item, "Remove") {
                for name in split_msbuild_list(remove) {
                    usings.remove(&name);
                }
            }
        }
    }
    usings
}

fn add_sdk_implicit_usings(source: &str, usings: &mut BTreeSet<String>) {
    let mut sdks = Vec::new();
    for (element, attr) in [("Project", "Sdk"), ("Sdk", "Name"), ("Import", "Sdk")] {
        for cap in static_item_regex(element, attr).captures_iter(source) {
            if let Some(raw) = cap.get(1) {
                sdks.extend(
                    raw.as_str()
                        .split(';')
                        .map(|s| s.trim().to_ascii_lowercase()),
                );
            }
        }
    }
    let is_web = sdks.iter().any(|s| s.starts_with("microsoft.net.sdk.web"));
    let is_worker = sdks
        .iter()
        .any(|s| s.starts_with("microsoft.net.sdk.worker"));
    let is_net = sdks.iter().any(|s| s.starts_with("microsoft.net.sdk"));
    if is_net || is_web || is_worker {
        usings.extend(NET_SDK_USINGS.iter().map(|s| (*s).to_string()));
    }
    if is_web {
        usings.extend(WEB_SDK_EXTRA_USINGS.iter().map(|s| (*s).to_string()));
    } else if is_worker {
        usings.extend(WORKER_SDK_EXTRA_USINGS.iter().map(|s| (*s).to_string()));
    }
}

fn has_attr(node: &roxmltree::Node<'_, '_>, name: &str) -> bool {
    attr_value(node, name).is_some()
}

fn attr_value<'a>(node: &'a roxmltree::Node<'_, '_>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|attr| attr.name().eq_ignore_ascii_case(name))
        .map(|attr| attr.value())
}

fn split_msbuild_list(raw: &str) -> impl Iterator<Item = String> + '_ {
    raw.split(';')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.strip_prefix("global::").unwrap_or(value).to_string())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "usings_tests.rs"]
mod tests;
