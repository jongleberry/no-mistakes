"use strict";

const { isLocalRequire, staticImportSource } = require("./async-target-bindings");
const { requireSource } = require("./async-target-sources");
const { literalString } = require("./module-mock-helpers");

const MODIFIERS = new Set(["only", "skip", "fixme", "fail"]);
const HOOKS = new Set(["beforeAll", "beforeEach", "afterAll", "afterEach"]);

function memberApi(owner, key, allowSteps) {
  if (!owner) return null;
  if (owner.kind === "opaque") return owner;
  if (owner.kind === "namespace") {
    if (key === null) return { kind: "opaque", reason: "dynamic Playwright test method" };
    if (key === "test" || (key === "default" && owner.source === "@playwright/test")) {
      return { kind: "test" };
    }
    return key === "mergeTests" ? { kind: "mergeTests" } : null;
  }
  if (owner.kind === "describe") return owner;
  if (owner.kind === "test" || owner.kind === "modifier") {
    if (key === null) return { kind: "opaque", reason: "dynamic Playwright test method" };
    if (key === "describe") return { kind: "describe" };
    if (MODIFIERS.has(key)) return { kind: "modifier", key };
    if (HOOKS.has(key)) return { kind: "hook", key };
    if (owner.kind === "test" && key === "extend") return { kind: "extend" };
    if (allowSteps && owner.kind === "test" && key === "step") return { kind: "step" };
  }
  return null;
}

function importedBindingName(node) {
  if (node.type === "ImportDefaultSpecifier") return "default";
  if (node.type === "ImportNamespaceSpecifier") return "*";
  return node.imported?.name ?? node.imported?.value ?? null;
}

function importRegistrar(def, modules, namespaceMember) {
  const source = staticImportSource(def);
  if (!source) return null;
  if (def.node.type === "TSImportEqualsDeclaration") {
    return modules.has(source) ? { kind: "untraced" } : null;
  }
  const imported = importedBindingName(def.node);
  if (!modules.has(source)) return imported === "test" ? { kind: "untraced" } : null;
  if (def.node.type === "ImportNamespaceSpecifier") return { kind: "namespace", source };
  return namespaceMember(source, imported);
}

function untracedCall(callNode, slot) {
  if (slot.kind === "fn") return { kind: "untraced", node: callNode, fn: slot.fn };
  return { kind: "opaque", node: callNode, reason: "an untraceable test binding" };
}

function registrarRequireSource(node, context, allowWrapped) {
  if (allowWrapped) return requireSource(node, context);
  if (node.callee.type !== "Identifier" || node.callee.name !== "require") return null;
  return isLocalRequire(node.callee, context) ? null : literalString(node.arguments[0]);
}

module.exports = { importRegistrar, memberApi, registrarRequireSource, untracedCall };
