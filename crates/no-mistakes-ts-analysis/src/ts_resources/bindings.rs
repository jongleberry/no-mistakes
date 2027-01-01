use super::ResourceCallKind;
use oxc_ast::ast::BindingPattern;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Binding {
    PathNamespace,
    DirectoryPath,
    Dirname,
    ModuleDirectory,
    ChildProcessNamespace,
    SyncLaunch,
    ScriptPath(usize),
    FileBase(usize),
    FileHelper(u32),
    FileParameter(u32, usize),
    FileLiteral(usize),
    HtmlBundle,
    BunServe,
    BunFile,
    FsNamespace,
    FsPromisesNamespace,
    FsMethod(ResourceCallKind),
    GlobNamespace,
    GlobMethod(ResourceCallKind),
    UrlNamespace,
    UrlConstructor,
    FileUrlToPath,
    WorkerConstructor,
    ProtoLoaderNamespace,
    ProtoLoaderMethod(ResourceCallKind),
    ProtobufNamespace,
    ProtobufMethod(ResourceCallKind),
    ProtobufRootConstructor,
    ProtobufRootInstance,
}

pub(super) fn import_binding(module: &str, imported: &str) -> Option<Binding> {
    match module {
        "path" | "node:path" => match imported {
            "*" | "default" => Some(Binding::PathNamespace),
            "dirname" => Some(Binding::Dirname),
            "join" | "resolve" => Some(Binding::DirectoryPath),
            _ => None,
        },
        "child_process" | "node:child_process" => match imported {
            "*" | "default" => Some(Binding::ChildProcessNamespace),
            "execFileSync" | "spawnSync" => Some(Binding::SyncLaunch),
            _ => None,
        },
        "bun" if imported == "serve" => Some(Binding::BunServe),
        "bun" if imported == "file" => Some(Binding::BunFile),
        "fs" | "node:fs" => match imported {
            "default" | "*" => Some(Binding::FsNamespace),
            "promises" => Some(Binding::FsPromisesNamespace),
            name => fs_method(name).map(Binding::FsMethod),
        },
        "fs/promises" | "node:fs/promises" => match imported {
            "default" | "*" => Some(Binding::FsPromisesNamespace),
            name => fs_promise_method(name).map(Binding::FsMethod),
        },
        "glob" | "fast-glob" | "tinyglobby" => match imported {
            "default" => Some(Binding::GlobMethod(ResourceCallKind::Glob)),
            "*" => Some(Binding::GlobNamespace),
            name => glob_method(name).map(Binding::GlobMethod),
        },
        "url" | "node:url" => match imported {
            "default" | "*" => Some(Binding::UrlNamespace),
            "URL" => Some(Binding::UrlConstructor),
            "fileURLToPath" => Some(Binding::FileUrlToPath),
            _ => None,
        },
        "worker_threads" | "node:worker_threads" => {
            (imported == "Worker").then_some(Binding::WorkerConstructor)
        }
        _ => proto_import_binding(module, imported),
    }
}

fn proto_import_binding(module: &str, imported: &str) -> Option<Binding> {
    match module {
        "@grpc/proto-loader" => match imported {
            "default" | "*" => Some(Binding::ProtoLoaderNamespace),
            name => proto_load_method(name).map(Binding::ProtoLoaderMethod),
        },
        "protobufjs" => match imported {
            "default" | "*" => Some(Binding::ProtobufNamespace),
            "Root" => Some(Binding::ProtobufRootConstructor),
            name => proto_load_method(name).map(Binding::ProtobufMethod),
        },
        _ => None,
    }
}

pub(super) fn proto_load_method(name: &str) -> Option<ResourceCallKind> {
    match name {
        "load" => Some(ResourceCallKind::ReadFile),
        "loadSync" => Some(ResourceCallKind::ReadFileSync),
        _ => None,
    }
}

pub(super) fn fs_method(name: &str) -> Option<ResourceCallKind> {
    match name {
        "readFile" => Some(ResourceCallKind::ReadFile),
        "readFileSync" => Some(ResourceCallKind::ReadFileSync),
        "readdir" => Some(ResourceCallKind::ReadDirectory),
        "readdirSync" => Some(ResourceCallKind::ReadDirectorySync),
        _ => None,
    }
}

pub(super) fn fs_promise_method(name: &str) -> Option<ResourceCallKind> {
    match name {
        "readFile" => Some(ResourceCallKind::ReadFile),
        "readdir" => Some(ResourceCallKind::ReadDirectory),
        _ => None,
    }
}

pub(super) fn glob_method(name: &str) -> Option<ResourceCallKind> {
    match name {
        "glob" => Some(ResourceCallKind::Glob),
        "sync" | "globSync" => Some(ResourceCallKind::GlobSync),
        _ => None,
    }
}

pub(crate) fn binding_names(pattern: &BindingPattern<'_>) -> Vec<String> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => vec![id.name.to_string()],
        BindingPattern::ObjectPattern(object) => object
            .properties
            .iter()
            .flat_map(|property| binding_names(&property.value))
            .collect(),
        BindingPattern::ArrayPattern(array) => array
            .elements
            .iter()
            .filter_map(|e| e.as_binding_pattern())
            .flat_map(binding_names)
            .collect(),
        BindingPattern::AssignmentPattern(assignment) => binding_names(&assignment.left),
    }
}
