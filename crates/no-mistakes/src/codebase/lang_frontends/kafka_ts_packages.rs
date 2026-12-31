use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, VariableDeclaration};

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
    let non_kafka = !nest && !kafka && is_non_kafka_package(source);
    (nest, kafka, non_kafka)
}

pub(super) fn is_non_kafka_package(source: &str) -> bool {
    source.starts_with("node:") || matches_pkg(source, NON_KAFKA_PACKAGES)
}

pub(super) fn has_relevant_require(decl: &VariableDeclaration<'_>) -> bool {
    decl.declarations.iter().any(|declarator| {
        declarator
            .init
            .as_ref()
            .map(unwrap_ts_wrappers)
            .and_then(require_source)
            .is_some_and(|src| !is_non_kafka_package(src.as_ref()))
    })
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

fn matches_pkg(source: &str, packages: &[&str]) -> bool {
    packages.iter().any(|pkg| {
        source == *pkg
            || source
                .strip_prefix(pkg)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}
