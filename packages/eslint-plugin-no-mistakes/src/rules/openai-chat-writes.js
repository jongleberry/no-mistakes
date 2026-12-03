"use strict";

const { unwrapTransparentParent } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { propertyName } = require("./ast-property-name");
const { ARRAY_METHODS } = require("./no-object-mutation-ast");
const { arrayIndex } = require("./openai-chat-array");
const { MAX_DEPTH, computedName, segmentName } = require("./openai-chat-path");
const { arrayHolder, isAssigned } = require("./openai-chat-write-target");

const referenceFactsByContext = new WeakMap();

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
    names.push(segmentName(member, context) ?? null);
    current = valueParent(member);
  }
  return { node: current, names, member };
}

function mutationReceiver(chain) {
  const { node, names, member } = chain;
  if (
    member &&
    node.parent?.type === "CallExpression" &&
    node.parent.callee === unwrapTransparentParent(member)
  ) {
    const method = names.at(-1);
    if (method === null || ARRAY_METHODS.has(method)) return names.slice(0, -1);
  }
  return null;
}

function blocksProperty(write, path) {
  const limit = Math.min(write.length, path.length);
  for (let index = 0; index < limit; index += 1) {
    if (path[index] != null && write[index] != null && write[index] !== path[index]) return false;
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
  if (chain.names.includes(null)) return;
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
  const mutations = [];
  const holders = [];
  for (const reference of variable.references) {
    const chain = memberChain(reference.identifier, context);
    if (isAssigned(chain.node)) writes.push({ path: chain.names, rebinding: !chain.member });
    else {
      const receiver = mutationReceiver(chain);
      if (receiver) mutations.push(receiver);
    }
    addAliasReferences(chain, context, aliases);
    const holder = arrayHolder(valueParent(reference.identifier), context);
    if (holder) holders.push(holder);
  }
  const result = { writes, aliases, mutations, holders };
  facts.set(variable, result);
  return result;
}

function containedArrayWritten(variable, path, context, { base, shallowOnly, minIndex }) {
  return referenceFacts(variable, context).holders.some(({ variable: holder, key }) => {
    const { writes, mutations } = referenceFacts(holder, context);
    const underHolder = (segments) =>
      segments.length > 1 && (segments[0] === key || segments[0] === null);
    return (
      writes.some(
        ({ path: written }) =>
          underHolder(written) && writeBlocks(written.slice(1), path, shallowOnly, minIndex),
      ) ||
      mutations.some(
        (receiver) =>
          underHolder(receiver) &&
          receiver.length === base.length + 1 &&
          blocksProperty(receiver.slice(1), base),
      )
    );
  });
}

function writeBlocks(written, path, shallowOnly, minIndex) {
  return (
    ((!shallowOnly || written.length <= path.length) && blocksProperty(written, path)) ||
    blocksGrowth(written, minIndex)
  );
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
  arrayPath = null,
) {
  if (!variable || seen.has(variable)) return false;
  if (budget.remaining <= 0) return true;
  budget.remaining -= 1;
  const next = new Set(seen).add(variable);
  const { writes, aliases, mutations } = referenceFacts(variable, context);
  if (
    arrayPath &&
    mutations.some(
      (receiver) => receiver.length === arrayPath.length && blocksProperty(receiver, arrayPath),
    )
  ) {
    return true;
  }
  if (
    writes.some(
      ({ path: written, rebinding }) =>
        (!isAlias || !rebinding) && writeBlocks(written, path, shallowOnly, minIndex),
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
          complete && arrayPath && prefix.length <= arrayPath.length && blocksProperty(prefix, arrayPath)
            ? arrayPath.slice(prefix.length)
            : null,
        )),
  );
}

function arrayPropertyBlocked(
  variable,
  path,
  context,
  { base = [], shallowOnly = false, minIndex = null } = {},
) {
  if (variable && containedArrayWritten(variable, path, context, { base, shallowOnly, minIndex }))
    return true;
  return propertyBlocked(
    variable,
    path,
    context,
    new Set(),
    false,
    shallowOnly,
    { remaining: 64 },
    minIndex,
    base,
  );
}

module.exports = { arrayPropertyBlocked, propertyBlocked };
