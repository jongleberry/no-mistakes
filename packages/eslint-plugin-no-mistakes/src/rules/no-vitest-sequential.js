"use strict";
const { VI_MODULES } = require("./test-modules");

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { unwrapSequence: unwrap } = require("./async-ast");
const { requireResolution, requireSource } = require("./async-target-sources");
const { literalString } = require("./logical-call");
const { reportUnanalyzable, UNANALYZABLE_SCHEMA } = require("./rule-unanalyzable");
const {
  destructuredFromNamespace,
  hasSequentialOption,
  recordImportEquals,
  recordRequire,
  recordVitestImport,
  unresolvedSequential,
} = require("./no-vitest-sequential-loads");
const {
  chainInfo,
  constInit,
  hasSequentialMember,
  isModuleExecutionScope,
  isUnshadowedNamespace,
  moduleScope,
  staticName,
} = require("./no-vitest-sequential-ast");
const { forwardedCallee, rejectedRunner } = require("./no-vitest-sequential-require");
const { resolveVariable } = require("./test-no-shared-state-aliases");

const TEST_NAMES = new Set(["test", "it", "describe"]);
const TEST_FILE_PATTERN = /\.(?:test|spec)\.[cm]?[jt]sx?$/;

const isTestFile = (filename) => TEST_FILE_PATTERN.test(filename.replace(/\\/g, "/"));

function unresolvedRegistration(node, context, namespaces) {
  const sequential =
    hasSequentialMember(node.callee) ||
    chainInfo(node.callee, context).names.includes("sequential") ||
    hasSequentialOption(node);
  return sequential && unresolvedSequential(forwardedCallee(node.callee), context, namespaces);
}

function acceptsRunner(root, context, namespaces) {
  const variable = resolveVariable(root, context);
  if (!variable || variable.defs.length === 0) return true;
  if (variable.defs.length !== 1) return false;
  const def = variable.defs[0];
  if (def.type !== "ImportBinding" && !moduleScope(root, context)) return false;
  if (def.type === "Variable" && requireResolution(def.node?.init, context)?.source === null) {
    return false;
  }
  if (rejectedRunner(root, context, namespaces)) return false;
  if (def.parent?.importKind === "type" || def.node?.importKind === "type") return false;
  if (def.type !== "ImportBinding") return !isUnshadowedNamespace(root, context, namespaces);
  if (def.node?.type === "ImportNamespaceSpecifier") return namespaces.has(root.name);
  if (def.node?.type === "ImportDefaultSpecifier")
    return !VI_MODULES.has(def.parent?.source?.value);
  const imported = staticName(def.node?.imported, false);
  const source = def.parent?.source?.value;
  if (VI_MODULES.has(source) && !TEST_NAMES.has(imported)) return false;
  if (source && !VI_MODULES.has(source) && TEST_NAMES.has(imported) && imported !== root.name)
    return false;
  return true;
}

function destructuredTest(node, context, namespaces) {
  if (node?.type !== "Identifier") return false;
  const variable = resolveVariable(node, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (def?.type !== "Variable" || def.node.id?.type !== "ObjectPattern") return false;
  if (def.node.parent?.kind !== "const" && !isModuleExecutionScope(variable.scope?.variableScope))
    return false;
  if (variable.references.some((reference) => reference.isWrite() && !reference.init)) return false;
  const fromNamespace = destructuredFromNamespace(def.node.init, context, namespaces);
  if (!fromNamespace && !VI_MODULES.has(requireSource(def.node.init, context))) return false;
  return def.node.id.properties.some((property) => {
    if (property.type !== "Property") return false;
    let value = property.value;
    while (value?.type === "AssignmentPattern") value = value.left;
    const key = property.computed ? literalString(property.key) : staticName(property.key, false);
    return value?.type === "Identifier" && value.name === node.name && TEST_NAMES.has(key);
  });
}

function isSequentialCall(node, context, roots, namespaces) {
  const matches = (info) => {
    if (!info.root) return false;
    const accepted = acceptsRunner(info.root, context, namespaces);
    const named = info.names.every((name) => name !== null);
    const known =
      (accepted && named && roots.has(info.root.name)) ||
      (isUnshadowedNamespace(info.root, context, namespaces) &&
        named &&
        info.names.some((name) => TEST_NAMES.has(name))) ||
      (named && destructuredTest(info.root, context, namespaces)) ||
      (named && TEST_NAMES.has(info.vitestExport));
    return known && (info.names.includes("sequential") || hasSequentialOption(node));
  };
  // A const alias of a non-runner still keeps the local runner name.
  return matches(chainInfo(node.callee, context)) || matches(chainInfo(node.callee, null));
}

module.exports = Object.assign(
  rule(
    {
      type: "problem",
      docs: { description: "disallow Vitest sequential test modifiers", recommended: false },
      schema: [
        {
          type: "object",
          additionalProperties: false,
          properties: { unanalyzable: UNANALYZABLE_SCHEMA },
        },
      ],
      messages: {
        sequential: "Use parallel tests instead of .sequential.",
        unanalyzable:
          "Cannot tell whether {{subject}} runs tests sequentially. Use a static vitest import.",
      },
    },
    (context) => {
      const suppressed = ruleSuppression(context, "no-vitest-sequential");
      const pending = [];
      const state = {
        namespaces: new Set(),
        roots: new Set(TEST_NAMES),
        usesVitest: false,
      };
      const visitCall = (node) => {
        if (!isSequentialCall(node, context, state.roots, state.namespaces)) {
          const inner = unwrap(node.callee);
          if (
            inner?.type === "CallExpression" &&
            unresolvedRegistration(inner, context, state.namespaces)
          )
            return;
          if (unresolvedRegistration(node, context, state.namespaces) && !suppressed(node)) {
            reportUnanalyzable(context, node.callee, "this call");
          }
          return;
        }
        if (suppressed(node)) return;
        const inner = unwrap(node.callee);
        if (
          inner?.type === "CallExpression" &&
          isSequentialCall(inner, context, state.roots, state.namespaces)
        )
          return;
        context.report({ node: node.callee, messageId: "sequential" });
      };
      return {
        ImportDeclaration(node) {
          recordVitestImport(node, state);
        },
        TSImportEqualsDeclaration(node) {
          recordImportEquals(node, state);
        },
        VariableDeclarator(node) {
          recordRequire(node, state, context);
        },
        CallExpression(node) {
          pending.push(node);
          if (
            !state.usesVitest &&
            (chainInfo(node.callee, context).vitestExport !== undefined ||
              unresolvedRegistration(node, context, state.namespaces))
          ) {
            state.usesVitest = true;
          }
        },
        "Program:exit"() {
          if (!isTestFile(context.filename) && !state.usesVitest) return;
          for (const node of pending) visitCall(node);
        },
      };
    },
  ),
  { __test: { constInit, destructuredTest, hasSequentialMember, hasSequentialOption, staticName } },
);
