"use strict";

const { ruleSuppression } = require("../rule-suppression");
const { unwrapSequence } = require("./async-ast");
const { resultDiscarded } = require("./restricted-api-usage-discard");
const { optionsSchema } = require("./restricted-api-usage-schema");
const { declarationBan } = require("./restricted-api-usage-declarations");
const { importEqualsBinding, sourceMatcher } = require("./restricted-api-usage-sources");
const {
  findingMessage,
  mergeVisitors,
  rememberFinding,
  strictVisitors,
} = require("./restricted-api-usage-strict");
const { isLocalRequire, memberPropertyName, resolveVariable } = require("./async-target-bindings");
const {
  matches,
  namespaceBinding: resolveNamespace,
  namespaceVisitors,
} = require("./restricted-api-usage-namespace");

module.exports = {
  meta: {
    type: "problem",
    docs: { description: "restrict configured API imports and calls", recommended: false },
    schema: [optionsSchema],
    messages: {
      restrictedApi: "{{message}}",
      computedSpecifier:
        "Computed module specifier in {{loader}}(). Write a static specifier so restricted modules can be checked.",
      unanalyzable:
        "Cannot tell whether this member of {{name}} is restricted. Write a static member so the restricted API can be checked.",
    },
  },
  create(context) {
    const rawOptions = context.options[0] || {};
    const includeTypeImports = Boolean(rawOptions.includeTypeImports);
    const reportComputedSpecifiers = Boolean(rawOptions.reportComputedSpecifiers);
    const targets = (rawOptions.targets || []).map((target, index) => ({
      ...target,
      matchesSource: sourceMatcher(target, index),
      imported: target.importedNamePattern ? new RegExp(target.importedNamePattern) : null,
      call: target.callNamePattern ? new RegExp(target.callNamePattern) : null,
    }));
    if (!targets.length && !reportComputedSpecifiers) return {};
    const suppressed = ruleSuppression(context, "restricted-api-usage");
    const bindings = new Map();
    const reported = new WeakMap();
    const hasCallTargets = targets.some((target) => target.call);
    function report(node, target, name, rewrite = "") {
      if (suppressed(node)) return;
      const message = findingMessage(target, name, rewrite);
      if (!rememberFinding(reported, node, message)) return;
      context.report({ node, messageId: "restrictedApi", data: { message } });
    }
    // `require()` without an argument loads nothing.
    function reportComputed(node, source) {
      if (!source || suppressed(node)) return;
      const loader = node.type === "ImportExpression" ? "import" : "require";
      context.report({ node, messageId: "computedSpecifier", data: { loader } });
    }
    const resolved = namespaceVisitors({
      context,
      targets,
      report,
      bindings,
      suppressed,
      includeTypeImports,
      foldConstants: reportComputedSpecifiers,
      reportComputed: reportComputedSpecifiers ? reportComputed : null,
    });
    function recordImports(program) {
      for (const node of program.body) {
        if (
          node.type === "ExportNamedDeclaration" &&
          node.declaration?.type === "TSImportEqualsDeclaration"
        ) {
          const equals = importEqualsBinding(node.declaration, includeTypeImports);
          if (equals && !declarationBan(targets, node.declaration, includeTypeImports)) {
            resolved.sourceLoad(node.declaration, equals.source);
          }
          continue;
        }
        if (node.type !== "ImportDeclaration") continue;
        const declTypeOnly = node.importKind === "type";
        if (declTypeOnly && !includeTypeImports) continue;
        const banned = declarationBan(targets, node, includeTypeImports);
        for (const specifier of node.specifiers) {
          const specTypeOnly = declTypeOnly || specifier.importKind === "type";
          if (specTypeOnly && !includeTypeImports) continue;
          // A default import is the default value, not a module namespace.
          const name =
            specifier.type === "ImportSpecifier"
              ? (specifier.imported.name ?? specifier.imported.value)
              : specifier.type === "ImportDefaultSpecifier"
                ? "default"
                : null;
          if (!specTypeOnly || name === null) {
            bindings.set(resolveVariable(specifier.local, context), {
              source: node.source.value,
              name,
              typeOnly: specTypeOnly,
            });
          }
          if (name === null || banned) continue;
          for (const target of targets) {
            if (
              (!target.matchesSource || target.matchesSource(node.source.value)) &&
              target.imported?.test(name)
            ) {
              report(specifier, target, name);
            }
          }
        }
      }
    }
    function namespaceBinding(expression) {
      return resolveNamespace(expression, context, bindings, {
        includeTypeImports,
        foldConstants: reportComputedSpecifiers,
      });
    }
    function invocation(node) {
      const callee = unwrapSequence(node.callee);
      if (
        callee.type === "Identifier" &&
        callee.name === "require" &&
        !isLocalRequire(callee, context)
      ) {
        resolved.dynamicSource(node, node.arguments[0]);
      }
      if (!targets.length || (!bindings.size && !hasCallTargets)) return;
      const isMember = callee.type === "MemberExpression";
      const name =
        callee.type === "Identifier" ? callee.name : isMember ? memberPropertyName(callee) : null;
      const binding =
        callee.type === "Identifier" && bindings.size
          ? bindings.get(resolveVariable(callee, context))
          : null;
      const runtimeBinding = binding?.typeOnly ? null : binding;
      const namespace = isMember ? namespaceBinding(callee.object) : null;
      for (const target of targets) {
        // Namespace accesses report at the member itself, including calls.
        if (matches(target, namespace, name)) continue;
        const lexical =
          name !== null &&
          target.call?.test(name) &&
          (!target.discardedResultOnly || resultDiscarded(node));
        if (lexical || matches(target, runtimeBinding, runtimeBinding?.name ?? null)) {
          report(node, target, runtimeBinding?.name ?? name);
        }
      }
    }
    const strict = targets.some((target) =>
      Object.keys(target).some((key) =>
        /^(reference|declaration|property|destructure|construct)Name/.test(key),
      ),
    );
    function importDeclaration(node) {
      const banned = declarationBan(targets, node, includeTypeImports);
      if (banned) report(node, banned.target, banned.source);
    }
    const base = {
      Program: recordImports,
      ImportDeclaration: importDeclaration,
      TSImportEqualsDeclaration: importDeclaration,
      CallExpression: invocation,
      ...resolved.visitors,
      ImportExpression(node) {
        resolved.dynamicSource(node, node.source);
      },
    };
    return strict ? mergeVisitors(base, strictVisitors(targets, report)) : base;
  },
};
