"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const helpers = require("./postgres-runtime-helpers");
const { resolveVariable, unwrapTs } = require("./postgres-query-text");
const { reportUnanalyzable, unanalyzablePolicy } = require("./postgres-unanalyzable");

const {
  executedQueryText,
  executorBindings,
  callDisposition,
  executorOptionDefaults,
  executorOptionSchema,
  firstCallArgument,
  isManualTransactionText,
  isOwnerFile,
  sqlStatementBindings,
} = helpers;

// Only supplement legacy text recovery. Each hop stays in its declaring scope
// and reads a completed, unwritten const initializer; no runtime SQL evaluation.
function constChainText(argument, context) {
  let node = unwrapTs(argument);
  const seen = new Set();
  while (node?.type === "Identifier") {
    const variable = resolveVariable(node, context);
    if (!variable || seen.has(variable) || variable.defs.length !== 1) return null;
    seen.add(variable);
    const def = variable.defs[0];
    if (
      def.node.type !== "VariableDeclarator" ||
      def.node.id.type !== "Identifier" ||
      def.parent.kind !== "const" ||
      !def.node.init ||
      context.sourceCode.getScope(node) !== variable.scope ||
      def.node.init.range[1] > node.range[0] ||
      variable.references.some(
        (reference) =>
          (reference.isWrite() && !reference.init) ||
          context.sourceCode.getScope(reference.identifier) !== variable.scope,
      )
    )
      return null;
    node = unwrapTs(def.node.init);
  }
  if (node?.type === "Literal" && typeof node.value === "string") return node.value;
  if (node?.type === "TemplateLiteral" && node.expressions.length === 0)
    return node.quasis[0].value.cooked;
  return null;
}

module.exports = Object.assign(
  rule(
    {
      type: "problem",
      docs: {
        description:
          "disallow manual BEGIN, START TRANSACTION, COMMIT, and ROLLBACK executor calls",
        recommended: false,
      },
      schema: [
        executorOptionSchema({
          taggedExecutorNames: { type: "array", items: { type: "string" } },
          rawQueryMethods: { type: "array", items: { type: "string" } },
          transactionHelper: { type: "string", minLength: 1 },
          owners: { type: "array", items: { type: "string" } },
        }),
      ],
      messages: {
        unanalyzableSql:
          "Cannot check this raw SQL for manual transaction control. Pass a SQL literal or a const initialized with a SQL literal.",
        unanalyzable:
          "This query executor is not a static import, require, or import-equals binding. Write the module specifier as a string literal so a manual transaction can be judged. A dynamic module is not a clean result.",
        manualTransaction:
          "Do not execute BEGIN, START TRANSACTION, COMMIT, or ROLLBACK through a query executor. Use {{helper}} so the owner helper owns transaction lifecycle.",
      },
    },
    (context) => {
      const options = executorOptionDefaults(context.options?.[0] ?? {});
      const suppressed = ruleSuppression(context, "postgres-no-manual-transaction");
      if (isOwnerFile(context.filename, options.owners)) return {};
      let bindings = new Set();
      let statements;
      function queryText(argument) {
        // Only identifiers can fall back to the whole-program SQL table.
        if (unwrapTs(argument)?.type === "Identifier")
          statements ??= sqlStatementBindings(context.sourceCode.ast);
        return (
          executedQueryText(argument, statements, context) ?? constChainText(argument, context)
        );
      }

      const config = context.options?.[0] ?? {};
      function taggedExecutor(expression) {
        const name = unwrapTs(expression);
        if (name?.type !== "Identifier" || !config.taggedExecutorNames?.length) return false;
        const def = resolveVariable(name, context)?.defs[0];
        return (
          def?.node.type === "ImportSpecifier" &&
          def.node.importKind !== "type" &&
          def.parent.importKind !== "type" &&
          (!options.importSpecifier || def.parent.source.value === options.importSpecifier) &&
          config.taggedExecutorNames.includes(def.node.imported.name)
        );
      }
      function reportManual(node, text) {
        if (!isManualTransactionText(text)) return;
        const helper = config.transactionHelper ?? "withTransaction / withTransactionOptions";
        context.report({ node, messageId: "manualTransaction", data: { helper } });
      }

      return {
        TaggedTemplateExpression(node) {
          if (suppressed(node) || !taggedExecutor(node.tag)) return;
          reportManual(node, executedQueryText(node.quasi, statements, context));
        },
        Program(node) {
          // Transaction control must not disappear when a selected query receiver is unknown.
          bindings = executorBindings(node, options, context.filename, context, true);
        },
        CallExpression(node) {
          if (suppressed(node)) return;
          const callee = unwrapTs(node.callee);
          if (
            callee.type === "MemberExpression" &&
            !callee.computed &&
            config.rawQueryMethods?.includes(callee.property.name) &&
            taggedExecutor(callee.object)
          ) {
            const sql = node.arguments[0];
            const text = queryText(sql);
            if (text == null) {
              reportUnanalyzable(
                context,
                node,
                unanalyzablePolicy(context.options?.[0]),
                "unanalyzableSql",
              );
            } else {
              reportManual(node, text);
            }
            return;
          }
          const disposition = callDisposition(node, bindings);
          if (!disposition) return;
          const text = queryText(firstCallArgument(node, bindings));
          if (disposition === "unresolved") {
            if (text != null && !isManualTransactionText(text)) return;
            reportUnanalyzable(context, node, unanalyzablePolicy(context.options?.[0]));
            return;
          }
          reportManual(node, text);
        },
      };
    },
  ),
  { __test: helpers },
);
