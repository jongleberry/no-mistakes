"use strict";
const { VI_MODULES } = require("./test-modules");

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { stableConstInitializer } = require("./async-target-bindings");
const { requireResolution, requireSource } = require("./async-target-sources");
const { literalString } = require("./logical-call");
const { resolveVariable } = require("./test-no-shared-state-aliases");
const TEST_NAMES = new Set(["test", "it", "describe"]);

function staticName(node, computed) {
  node = unwrapExpression(node);
  if (!node) return null;
  if (computed && node.type === "Identifier") return null;
  if (!computed && typeof node.name === "string" && node.type !== "Literal") return node.name;
  return literalString(node);
}

function patternTests(pattern) {
  const found = [];
  for (const property of pattern?.properties || []) {
    if (property.type !== "Property") continue;
    let value = property.value;
    while (value?.type === "AssignmentPattern") value = value.left;
    if (value?.type !== "Identifier") continue;
    const key = property.computed
      ? literalString(property.key)
      : property.key?.type === "Identifier"
        ? property.key.name
        : literalString(property.key);
    if (key === null) found.push({ dynamic: true, local: value });
    else if (TEST_NAMES.has(key)) found.push({ key, local: value });
  }
  return found;
}

function hasLaterWrite(variable) {
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function bindingRoot(node) {
  let current = unwrapSequence(node);
  while (current?.type === "MemberExpression" || current?.type === "CallExpression") {
    current = unwrapSequence(current.type === "CallExpression" ? current.callee : current.object);
  }
  return current?.type === "Identifier" ? current : null;
}

function moduleScope(identifier, context) {
  return isModuleExecutionScope(resolveVariable(identifier, context)?.scope);
}

function hasLocalMemberInitializer(identifier, context) {
  const seen = new Set();
  let node = identifier;
  while (node?.type === "Identifier") {
    const scope = resolveVariable(node, context)?.scope?.variableScope;
    if (!scope || isModuleExecutionScope(scope)) return false;
    node = unwrapSequence(stableConstInitializer(node, context, seen));
  }
  return node?.type === "MemberExpression";
}

function isModuleExecutionScope(scope) {
  const kind = scope?.type;
  return (
    kind === "module" ||
    kind === "global" ||
    kind === "script" ||
    (kind === "function" && scope.block?.type === "Program")
  );
}

function isUnshadowedNamespace(identifier, context, namespaces) {
  if (!namespaces.has(identifier?.name)) return false;
  const variable = resolveVariable(identifier, context);
  if (!variable || variable.defs.length === 0) return true;
  if (variable.defs.length !== 1) return false;
  const def = variable.defs[0];
  if (def.type === "ImportBinding") {
    const kind = def.node?.type;
    return kind !== "ImportSpecifier" || staticName(def.node.imported, false) === "default";
  }
  return namespaceVariable(def, variable, context, namespaces);
}

function namespaceVariable(def, variable, context, namespaces, seen = new Set()) {
  if (def?.type === "ImportBinding") {
    const local = def.node.type === "TSImportEqualsDeclaration" ? def.node.id : def.node.local;
    return isUnshadowedNamespace(local, context, namespaces);
  }
  if (def?.type !== "Variable" || def.node?.id?.type !== "Identifier") return false;
  if (seen.has(variable) || hasLaterWrite(variable)) return false;
  seen.add(variable);
  if (VI_MODULES.has(requireSource(def.node.init, context))) return true;
  const init = unwrapExpression(def.node.init);
  if (def.node.parent?.kind !== "const" || init?.type !== "Identifier") return false;
  if (!namespaces.has(init.name)) return false;
  const next = resolveVariable(init, context);
  const nextDef = next?.defs.length === 1 ? next.defs[0] : null;
  return Boolean(nextDef && namespaceVariable(nextDef, next, context, namespaces, seen));
}

function constInit(node, context, seen) {
  if (!context || node?.type !== "Identifier") return null;
  const variable = resolveVariable(node, context);
  if (!isModuleExecutionScope(variable?.scope?.variableScope) || seen.has(variable)) return null;
  const def = variable.defs.length === 1 ? variable.defs[0] : null;
  if (def?.type !== "Variable" || def.node?.parent?.kind !== "const" || !def.node.init) return null;
  if (def.node.id.type !== "Identifier") return null;
  seen.add(variable);
  return def.node.init;
}

function chainInfo(node, context, seen = new Set()) {
  let current = unwrapSequence(node);
  const init = constInit(current, context, seen);
  if (init) current = unwrapSequence(init);
  if (current?.type === "MemberExpression") {
    const forwarded = staticName(current.property, current.computed);
    if (forwarded === "call" || forwarded === "apply") {
      current = unwrapSequence(current.object);
      const init = constInit(current, context, seen);
      if (init) current = unwrapSequence(init);
    }
  }
  const names = [];
  let vitestExport;
  while (current?.type === "MemberExpression" || current?.type === "CallExpression") {
    if (current.type === "CallExpression") {
      if (context && VI_MODULES.has(requireResolution(current, context)?.source)) {
        const exported = names.at(-1);
        vitestExport = (exported === "default" ? names.at(-2) : exported) ?? null;
      }
      current = unwrapSequence(current.callee);
      continue;
    }
    names.push(staticName(current.property, current.computed));
    current = unwrapSequence(current.object);
    const init = constInit(current, context, seen);
    if (init) current = unwrapSequence(init);
  }
  return {
    names,
    root: current?.type === "Identifier" ? current : null,
    vitestExport,
  };
}

const hasSequentialMember = (node) => chainInfo(node, null).names.includes("sequential");

module.exports = {
  bindingRoot,
  hasLaterWrite,
  chainInfo,
  constInit,
  hasSequentialMember,
  isUnshadowedNamespace,
  hasLocalMemberInitializer,
  isModuleExecutionScope,
  moduleScope,
  patternTests,
  staticName,
};
