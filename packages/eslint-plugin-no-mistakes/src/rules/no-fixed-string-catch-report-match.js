"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveImportedValue } = require("./configured-runtime-import");
const { constSegment } = require("./forbidden-member-chains-match");
const { importFact } = require("./import-resolution");
const { literalString, logicalCall, propertyName } = require("./module-mock-helpers");
const {
  catchUsesError,
  collectCatchCalls,
  findVariable,
  hasLaterWrite,
  hasOnlyFixedStringArgs,
} = require("./no-fixed-string-catch-report-analysis");
const { WILDCARD } = require("./no-fixed-string-catch-report-schema");

function staticKey(property) {
  if (property.type !== "Property") return null;
  if (property.computed) return literalString(unwrapExpression(property.key));
  return propertyName(property.key);
}

function memberKey(member, context) {
  if (!member.computed) return propertyName(member.property);
  const literal = literalString(unwrapExpression(member.property));
  if (literal !== null) return literal;
  const resolved = constSegment(member.property, context);
  return typeof resolved === "string" ? resolved : null;
}

function createAliasIndex(context) {
  const aliases = new Map();
  function recordVariable(id, entry) {
    if (id?.type !== "Identifier") return;
    const variable = findVariable(context.sourceCode, id);
    if (!variable || variable.defs.length !== 1) return;
    const def = variable.defs[0];
    if (def.type !== "Variable" || def.parent?.kind !== "const" || hasLaterWrite(variable)) return;
    aliases.set(variable, { variable, ...entry });
  }
  function walk(node) {
    if (!node?.type) return;
    if (node.type === "VariableDeclarator" && node.init) {
      if (node.id.type === "Identifier") {
        recordVariable(node.id, { node: unwrapSequence(node.init), suffix: [] });
      } else if (node.id.type === "ObjectPattern") {
        const base = unwrapSequence(node.init);
        for (const prop of node.id.properties) {
          if (prop.type !== "Property" || prop.value.type !== "Identifier") continue;
          const name = staticKey(prop);
          if (name !== null) recordVariable(prop.value, { node: base, suffix: [name] });
        }
      }
    }
    for (const key of context.sourceCode.visitorKeys[node.type] || []) {
      const value = node[key];
      if (Array.isArray(value)) {
        for (const child of value) walk(child);
      } else {
        walk(value);
      }
    }
  }
  return {
    record(program) {
      walk(program);
    },
    get(identifier) {
      const variable = findVariable(context.sourceCode, identifier);
      return variable ? aliases.get(variable) || null : null;
    },
  };
}

function decomposeCallee(expr, context, aliases, seen = new Set()) {
  const segments = [];
  let current = unwrapSequence(expr);
  while (current) {
    if (current.type === "MemberExpression") {
      const name = memberKey(current, context);
      if (name === null) return null;
      segments.unshift(name);
      current = unwrapSequence(current.object);
      continue;
    }
    if (current.type === "Identifier") {
      const alias = aliases.get(current);
      if (!alias || seen.has(alias.variable)) return { base: current, segments };
      seen.add(alias.variable);
      if (alias.suffix.length > 0) segments.unshift(...alias.suffix);
      current = alias.node;
      continue;
    }
    return { base: current, segments };
  }
  return null;
}

function matchesImportFact(resolved, reporter) {
  return Boolean(
    resolved &&
    !resolved.unresolved &&
    resolved.source === reporter.source &&
    (resolved.imported === reporter.imported || resolved.names?.includes(reporter.imported)),
  );
}

function matchImportReporter(callee, reporter, context, aliases) {
  const parts = decomposeCallee(callee, context, aliases);
  if (!parts) return false;
  if (reporter.member.length === 0) {
    if (parts.segments.length === 0) {
      return matchesImportFact(resolveImportedValue(parts.base, context), reporter);
    }
    if (matchesImportFact(resolveImportedValue(unwrapSequence(callee), context), reporter)) {
      return true;
    }
    if (parts.segments.length === 1) {
      const base = resolveImportedValue(parts.base, context);
      return Boolean(
        base &&
        !base.unresolved &&
        base.source === reporter.source &&
        base.imported === "default" &&
        parts.segments[0] === reporter.imported,
      );
    }
    return false;
  }
  if (parts.segments.length < reporter.member.length) return false;
  const split = parts.segments.length - reporter.member.length;
  for (let i = 0; i < reporter.member.length; i += 1) {
    if (parts.segments[split + i] !== reporter.member[i]) return false;
  }
  if (split === 0) {
    return matchesImportFact(resolveImportedValue(parts.base, context), reporter);
  }
  if (split === 1 && parts.segments[0] === reporter.imported) {
    const fact = importFact(parts.base, { sourceCode: context.sourceCode });
    if (fact?.kind === "namespace" && !fact.typeOnly && fact.module === reporter.source) {
      return true;
    }
  }
  let node = unwrapSequence(callee);
  for (let i = 0; i < reporter.member.length; i += 1) {
    if (node?.type !== "MemberExpression") return false;
    node = unwrapSequence(node.object);
  }
  return matchesImportFact(resolveImportedValue(node, context), reporter);
}

function matchCalleeReporter(callee, reporter, context, aliases) {
  const parts = decomposeCallee(callee, context, aliases);
  if (!parts) return false;
  const rooted = parts.base?.type === "Identifier";
  const full = rooted ? [parts.base.name, ...parts.segments] : parts.segments;
  if (full.length < reporter.parts.length) return false;
  const start = full.length - reporter.parts.length;
  if (!reporter.wildcard) {
    if (!rooted || start !== 0) return false;
  } else if (start === 0 && rooted) {
    return false;
  }
  for (let i = 0; i < reporter.parts.length; i += 1) {
    const part = reporter.parts[i];
    if (part !== WILDCARD && full[start + i] !== part) return false;
  }
  return true;
}

function matchesReporter(callee, reporter, context, aliases) {
  return reporter.kind === "import"
    ? matchImportReporter(callee, reporter, context, aliases)
    : matchCalleeReporter(callee, reporter, context, aliases);
}

function resolveReportedCall(callNode, reporters, context, aliases) {
  const directCallee = unwrapSequence(callNode.callee);
  const directMatches = reporters.filter((r) => matchesReporter(directCallee, r, context, aliases));
  if (directMatches.length > 0) return { matches: directMatches, args: callNode.arguments };
  const forwarded = logicalCall(
    callNode,
    (candidate) => reporters.some((r) => matchesReporter(candidate, r, context, aliases)),
    true,
  );
  if (!forwarded) return null;
  const targetCallee = unwrapSequence(forwarded.callee);
  const matches = reporters.filter((r) => matchesReporter(targetCallee, r, context, aliases));
  return matches.length > 0 ? { matches, args: forwarded.arguments } : null;
}

module.exports = {
  catchUsesError,
  collectCatchCalls,
  createAliasIndex,
  hasOnlyFixedStringArgs,
  resolveReportedCall,
};
