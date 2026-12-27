"use strict";

const { memberPathWritten, typedPathWritten } = require("./postgres-member-writes");

const { resolveVariable } = require("./postgres-query-text");
const {
  constFragment,
  isAppend,
  tsConstFragment,
} = require("./postgres-no-executor-adapter-sql-const");

function configuredTag(source, name, options) {
  return options.trustedSqlTags.some(
    (tag) =>
      tag.name === name &&
      tag.module &&
      (source === tag.module || source?.startsWith(`${tag.module}/`)),
  );
}

function fragment(node, context, options) {
  const { scalarArgument } = require("./postgres-no-executor-adapter-sql-scalar");
  const hole = (value) => scalarArgument(value, context);
  return constFragment(node, context, {
    local: (init) => literalSql(init, context, options, hole),
    ts:
      ({ checker, ts }) =>
      (init) =>
        tsLiteralSql(init, checker, ts, options, () => false),
  });
}

function hasTrustedSqlTag(node, context, options) {
  if (node?.type !== "TaggedTemplateExpression") return false;
  let root = node.tag;
  let suffix = "";
  while (
    root.type === "MemberExpression" &&
    !root.computed &&
    !root.optional &&
    root.property.type === "Identifier"
  ) {
    suffix = "." + root.property.name + suffix;
    root = root.object;
  }
  if (root.type !== "Identifier") return false;
  const variable = resolveVariable(root, context);
  if (!variable || variable.references.some((reference) => reference.isWrite())) return false;
  if (suffix && memberPathWritten(variable, suffix.slice(1).split("."), context)) return false;
  return Boolean(
    variable?.defs.some(
      (def) =>
        def.type === "ImportBinding" &&
        def.parent.importKind !== "type" &&
        def.node.importKind !== "type" &&
        ((def.node.type === "ImportDefaultSpecifier" &&
          !suffix &&
          configuredTag(def.parent.source.value, "default", options)) ||
          (def.node.type === "ImportSpecifier" &&
            configuredTag(def.parent.source.value, def.node.imported.name + suffix, options))),
    ),
  );
}

function literalSql(node, context, options, safeHole) {
  if (isAppend(node))
    return (
      literalSql(node.callee.object, context, options, safeHole) &&
      (literalSql(node.arguments[0], context, options, safeHole) ||
        fragment(node.arguments[0], context, options))
    );
  if (node?.type === "Literal" && typeof node.value === "string") return true;
  if (node?.type === "TemplateLiteral") return node.expressions.length === 0;
  return (
    node?.type === "TaggedTemplateExpression" &&
    Boolean(node.quasi.quasis[0]?.value.cooked?.trim()) &&
    hasTrustedSqlTag(node, context, options) &&
    node.quasi.expressions.every(safeHole)
  );
}

function tsLiteralSql(node, checker, ts, options, safeHole, program) {
  if (
    ts.isCallExpression(node) &&
    ts.isPropertyAccessExpression(node.expression) &&
    node.expression.name.text === "append" &&
    node.arguments.length === 1
  ) {
    const part = (value) => tsLiteralSql(value, checker, ts, options, safeHole, program);
    const judge = (init) => tsLiteralSql(init, checker, ts, options, () => false);
    return (
      part(node.expression.expression) &&
      (part(node.arguments[0]) ||
        tsConstFragment(node.arguments[0], { checker, ts, program }, judge))
    );
  }
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return true;
  if (!ts.isTaggedTemplateExpression(node)) return false;
  const head = ts.isTemplateExpression(node.template)
    ? node.template.head.text
    : node.template.text;
  if (!head.trim()) return false;
  if (
    ts.isTemplateExpression(node.template) &&
    !node.template.templateSpans.every((span) => safeHole(span.expression))
  )
    return false;
  let root = node.tag;
  let suffix = "";
  while (
    ts.isPropertyAccessExpression(root) &&
    !root.questionDotToken &&
    ts.isIdentifier(root.name)
  ) {
    suffix = "." + root.name.text + suffix;
    root = root.expression;
  }
  if (!ts.isIdentifier(root)) return false;
  if (suffix && typedPathWritten(root, suffix, checker, ts)) return false;
  const symbol = checker.getSymbolAtLocation(root);
  return Boolean(
    symbol?.declarations?.some((declaration) => {
      if (ts.isImportClause(declaration)) {
        return (
          !suffix &&
          !declaration.isTypeOnly &&
          configuredTag(declaration.parent.moduleSpecifier.text, "default", options)
        );
      }
      const source = declaration.parent?.parent?.parent?.moduleSpecifier?.text;
      const name = declaration.propertyName?.text ?? declaration.name?.text;
      return (
        !declaration.isTypeOnly &&
        !declaration.parent?.parent?.isTypeOnly &&
        configuredTag(source, name + suffix, options)
      );
    }),
  );
}

module.exports = { literalSql, hasTrustedSqlTag, tsLiteralSql };
