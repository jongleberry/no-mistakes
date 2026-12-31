use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

const HTTP_CHAIN_METHODS: &[&str] = &[
    "status",
    "code",
    "header",
    "headers",
    "type",
    "cookie",
    "redirect",
    "setHeader",
    "contentType",
    "json",
    "end",
];

// A method name alone says nothing about the return value of registry.status().
pub(super) fn is_http_reply_chain(
    mut call: &oxc_ast::ast::CallExpression<'_>,
    typed_reply: impl Fn(&Expression<'_>) -> bool,
) -> bool {
    loop {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return false;
        };
        if !HTTP_CHAIN_METHODS.contains(&member.property.name.as_str()) {
            return false;
        }
        match unwrap_ts_wrappers(&member.object) {
            Expression::CallExpression(inner) => call = inner,
            Expression::Identifier(id)
                if matches!(id.name.as_str(), "res" | "reply" | "response") =>
            {
                return true
            }
            root => return typed_reply(root),
        }
    }
}

pub(super) const NON_KAFKA_GLOBAL_TYPES: &[&str] = &[
    "Response",
    "WebSocket",
    "XMLHttpRequest",
    "MessagePort",
    "BroadcastChannel",
    "EventSource",
    "ServerResponse",
    "Socket",
    "Array",
    "ReadonlyArray",
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "Promise",
    "Date",
    "RegExp",
    "Error",
    "Buffer",
    "Uint8Array",
];

pub(super) const NON_KAFKA_GLOBALS: &[&str] = &[
    "console", "process", "window", "document", "Math", "JSON", "Object", "Array", "Promise",
];

const KAFKA_PACKAGES: &[&str] = &[
    "kafkajs",
    "kafka-node",
    "node-rdkafka",
    "@confluentinc/kafka-javascript",
    "@platformatic/kafka",
];

const NON_KAFKA_PACKAGES: &[&str] = &[
    "express",
    "fastify",
    "koa",
    "hono",
    "ws",
    "socket.io",
    "uWebSockets.js",
    "http",
    "https",
    "http2",
    "net",
    "tls",
    "dgram",
    "supertest",
    "undici",
    "axios",
    "got",
    "@nestjs/common",
    "@nestjs/core",
    "@nestjs/platform-express",
    "@nestjs/platform-fastify",
    "@nestjs/websockets",
    "bullmq",
    "bull",
    "ioredis",
    "redis",
    "pg",
    "typeorm",
    "prisma",
    "@prisma/client",
    "drizzle-orm",
    "mongoose",
    "rxjs",
];

pub(super) fn classify_source(source: &str) -> (bool, bool, bool) {
    let nest = source == "@nestjs/microservices" || source.starts_with("@nestjs/microservices/");
    let kafka = matches_pkg(source, KAFKA_PACKAGES);
    let non_kafka =
        !nest && !kafka && (source.starts_with("node:") || matches_pkg(source, NON_KAFKA_PACKAGES));
    (nest, kafka, non_kafka)
}

pub(super) fn require_source<'a>(expr: &'a Expression<'a>) -> Option<std::borrow::Cow<'a, str>> {
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if callee.name != "require" {
        return None;
    }
    let first = call.arguments.first()?.as_expression()?;
    let Expression::StringLiteral(literal) = unwrap_ts_wrappers(first) else {
        return None;
    };
    Some(js_literal(literal))
}

pub(super) fn has_member_access(source: &str, name: &str) -> bool {
    let bytes = source.as_bytes();
    source.match_indices(name).any(|(idx, _)| {
        let end = idx + name.len();
        if (idx > 0 && is_ident_byte(bytes[idx - 1]))
            || (end < bytes.len() && is_ident_byte(bytes[end]))
        {
            return false;
        }
        let mut back = idx;
        while back > 0 && bytes[back - 1].is_ascii_whitespace() {
            back -= 1;
        }
        back > 0
            && (bytes[back - 1] == b'.'
                || (back >= 2 && bytes[back - 2] == b'*' && bytes[back - 1] == b'/'))
    })
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

fn matches_pkg(source: &str, packages: &[&str]) -> bool {
    packages.iter().any(|pkg| {
        source == *pkg
            || source
                .strip_prefix(pkg)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}
