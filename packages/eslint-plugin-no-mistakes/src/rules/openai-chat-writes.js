"use strict";

const {
  isFunction,
  unwrapExpression,
  unwrapSequence,
  unwrapTransparentParent,
} = require("./async-ast");
const { resolveVariable, stableVariable } = require("./async-target-bindings");
const { propertyName } = require("./ast-property-name");
const { ARRAY_METHODS } = require("./no-object-mutation-ast");
const { arrayContainer, arrayIndex } = require("./openai-chat-array");
const { MAX_DEPTH, computedName, segmentName } = require("./openai-chat-path");
const { isAssigned } = require("./openai-chat-write-target");

const referenceFactsByContext = new WeakMap();

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function valueParent(node) {
  let current = unwrapTransparentParent(node);
  while (
    current.parent?.type === "SequenceExpression" &&
    current.parent.expressions.at(-1) === current
  ) {
    current = unwrapTransparentParent(current.parent);
  }
  return current;
}

function memberChain(identifier, context) {
  const names = [];
  let member = null;
  let current = valueParent(identifier);
  while (
    current.parent?.type === "MemberExpression" &&
    unwrapTransparentParent(current.parent.object) === current
  ) {
    member = current.parent;
    const name = segmentName(member, context);
    if (name == null) return { node: valueParent(member), names, member, complete: false };
    names.push(name);
    current = valueParent(member);
  }
  return { node: current, names, member, complete: true };
}

function writtenPath(chain, isArray) {
  const { node, names, member, complete } = chain;
  if (isAssigned(node)) return { path: names, rebinding: !member };
  if (
    member &&
    node.parent?.type === "CallExpression" &&
    node.parent.callee === unwrapTransparentParent(member)
  ) {
    if (complete && ARRAY_METHODS.has(names.at(-1))) {
      return { path: names.slice(0, -1), rebinding: false };
    }
    if (!complete && names.length === 0 && isArray()) {
      return { path: names, rebinding: false };
    }
  }
  return null;
}

function blocksProperty(write, path) {
  const limit = Math.min(write.length, path.length);
  for (let index = 0; index < limit; index += 1) {
    if (path[index] != null && write[index] !== path[index]) return false;
  }
  return true;
}

function collectAliases(target, context, aliases, prefix, depth = 0, complete = true) {
  if (target?.type === "Identifier") {
    const variable = resolveVariable(target, context);
    if (variable) aliases.push({ variable, prefix, complete });
    return;
  }
  if (target?.type !== "ObjectPattern") return;
  if (depth >= MAX_DEPTH) {
    aliases.push({ prefix, complete: false });
    return;
  }
  for (const property of target.properties) {
    if (property.type !== "Property") continue;
    const name = property.computed
      ? computedName(property.key, context)
      : propertyName(property.key);
    const known = complete && name != null;
    const value =
      property.value.type === "AssignmentPattern" ? property.value.left : property.value;
    collectAliases(value, context, aliases, known ? prefix.concat(name) : prefix, depth + 1, known);
  }
}

function blocksGrowth(write, minIndex) {
  return minIndex != null && arrayIndex(write[0]) && Number(write[0]) >= minIndex;
}

function addAliasReferences(chain, context, aliases) {
  if (!chain.complete) return;
  const parent = chain.node.parent;
  let target = null;
  if (parent?.type === "VariableDeclarator" && parent.init === chain.node) {
    target = parent.id;
  } else if (
    parent?.type === "AssignmentExpression" &&
    parent.operator === "=" &&
    parent.right === chain.node
  ) {
    target = parent.left;
  }
  collectAliases(target, context, aliases, chain.names);
}

function referenceFacts(variable, context) {
  let facts = referenceFactsByContext.get(context);
  if (!facts) {
    facts = new WeakMap();
    referenceFactsByContext.set(context, facts);
  }
  const cached = facts.get(variable);
  if (cached) return cached;

  const writes = [];
  const aliases = [];
  let isArray;
  for (const reference of variable.references) {
    const chain = memberChain(reference.identifier, context);
    const write = writtenPath(chain, () => {
      isArray ??= Boolean(arrayContainer(variable.defs[0]?.node.init, context));
      return isArray;
    });
    if (write) writes.push(write);
    addAliasReferences(chain, context, aliases);
  }
  const result = { writes, aliases };
  facts.set(variable, result);
  return result;
}

function propertyBlocked(
  variable,
  path,
  context,
  seen = new Set(),
  isAlias = false,
  shallowOnly = false,
  budget = { remaining: 64 },
  minIndex = null,
) {
  if (!variable || seen.has(variable)) return false;
  if (budget.remaining <= 0) return true;
  budget.remaining -= 1;
  const next = new Set(seen).add(variable);
  const { writes, aliases } = referenceFacts(variable, context);
  if (
    writes.some(
      ({ path: written, rebinding }) =>
        (!isAlias || !rebinding) &&
        (((!shallowOnly || written.length <= path.length) && blocksProperty(written, path)) ||
          blocksGrowth(written, minIndex)),
    )
  ) {
    return true;
  }
  return aliases.some(
    ({ variable: alias, prefix, complete }) =>
      (!shallowOnly || prefix.length <= path.length) &&
      blocksProperty(prefix, path) &&
      (!alias ||
        propertyBlocked(
          alias,
          complete ? path.slice(prefix.length) : [],
          context,
          next,
          true,
          shallowOnly && complete,
          budget,
          complete && prefix.length === 0 ? minIndex : null,
        )),
  );
}

function hasLaterWrite(node, context) {
  const variable = resolveVariable(node, context);
  if (!variable) return false;
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function singleInit(node, context) {
  return stableVariable(node, context)?.defs[0].node.init ?? null;
}

function localCallable(node, context, seen = new Set(), depth = 0) {
  node = unwrap(node);
  if (isFunction(node)) return { kind: "function", node, depth };
  if (node.type === "ClassExpression") return { kind: "class", node, depth };
  if (node.type !== "Identifier" || seen.has(node) || depth >= MAX_DEPTH) return null;
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1) return null;
  const def = variable.defs[0];
  if (
    (def.type === "FunctionName" || def.type === "ClassName" || isFunction(def.node)) &&
    hasLaterWrite(node, context)
  ) {
    return null;
  }
  if (def.type === "FunctionName") return { kind: "function", node: def.node, depth };
  if (def.type === "ClassName") return { kind: "class", node: def.node, depth };
  const initNode = singleInit(node, context);
  if (!initNode) return null;
  const init = unwrap(initNode);
  if (isFunction(init)) return { kind: "function", node: init, depth };
  if (init?.type === "ClassExpression") return { kind: "class", node: init, depth };
  return init?.type === "Identifier"
    ? localCallable(init, context, new Set(seen).add(node), depth + 1)
    : null;
}

module.exports = { hasLaterWrite, localCallable, propertyBlocked, singleInit };
