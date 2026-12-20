"use strict";

const { policy, list, text, object, inFile, key, globalName, unwrap } = require("./local-policy");
const { traceFactory, moduleMatch } = require("./factory-origin");

const target = object({ source: text, factories: list(text), owners: list(text) }, [
  "source",
  "factories",
  "owners",
]);

function invoked(context, node) {
  const callee = unwrap(node.callee);
  if (callee.type !== "MemberExpression") return [callee];
  const name = key(context, callee);
  if (["apply", "construct"].includes(name) && globalName(context, callee.object, "Reflect"))
    return [node.arguments[0]];
  return ["call", "apply"].includes(name) ? [callee, callee.object] : [callee];
}

module.exports = policy(
  "restricted-factory-usage",
  "Invoke or export this factory only from its owner.",
  { targets: list(target) },
  ["targets"],
  (context, options, report) => {
    const targets = options.targets.filter(
      (item) => item.factories && item.owners && !item.owners.some((file) => inFile(context, file)),
    );
    if (!targets.length) return {};
    const returns = new WeakMap();
    const writes = new WeakMap();
    const uses = [];
    function use(node, value, exporting = false) {
      uses.push({ node, values: [value], exporting });
    }
    return {
      ReturnStatement(node) {
        let fn = node.parent;
        while (
          fn &&
          !["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"].includes(
            fn.type,
          )
        )
          fn = fn.parent;
        if (!fn) return;
        if (!returns.has(fn)) returns.set(fn, []);
        returns.get(fn).push(node);
      },
      CallExpression(node) {
        uses.push({ node, values: invoked(context, node), exporting: false });
      },
      NewExpression(node) {
        use(node, node.callee);
      },
      TaggedTemplateExpression(node) {
        use(node, node.tag);
      },
      Decorator(node) {
        use(node, node.expression);
      },
      TSExportAssignment(node) {
        use(node, node.expression, true);
      },
      ExportDefaultDeclaration(node) {
        use(node, node.declaration, true);
      },
      ExportAllDeclaration(node) {
        if (
          node.exportKind !== "type" &&
          targets.some(
            (item) =>
              item.source === node.source.value &&
              (node.exported || item.factories.some((name) => name !== "default")),
          )
        )
          report(node);
      },
      ExportNamedDeclaration(node) {
        if (node.exportKind === "type") return;
        for (const spec of node.specifiers) {
          if (spec.exportKind === "type") continue;
          if (!node.source) use(spec, spec.local, true);
          else if (
            targets.some((item) =>
              moduleMatch(item, node.source.value, spec.local.name ?? spec.local.value, [], true),
            )
          )
            report(spec);
        }
        if (node.declaration?.type === "VariableDeclaration") {
          for (const variable of context.sourceCode.getDeclaredVariables(node.declaration)) {
            for (const id of variable.identifiers) use(id, id, true);
          }
        }
      },
      "Program:exit"() {
        for (const { node, values, exporting } of uses) {
          if (
            values.some((value) =>
              targets.some((item) =>
                traceFactory(context, item, returns, value, exporting, writes),
              ),
            )
          )
            report(node);
        }
      },
    };
  },
);
