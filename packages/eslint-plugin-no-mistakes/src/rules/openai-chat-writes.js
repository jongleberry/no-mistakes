"use strict";

const { unwrapTransparentParent } = require("./async-ast");
const {
  blocksProperty,
  mutationFact,
  mutationMatches,
  pathAfterArrayMove,
} = require("./openai-chat-write-mutation");
const { segmentName } = require("./openai-chat-path");
const {
  aliasArrayBase,
  aliasValueParent,
  arrayHolder,
  collectAliases,
  isAssigned,
  valueParent,
  writeBlocks,
} = require("./openai-chat-write-target");

const referenceFactsByContext = new WeakMap();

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

function collectAliasReference(chain, context, aliases) {
  if (chain.names.includes(null)) return;
  const value = aliasValueParent(chain.node, context);
  const parent = value.parent;
  let target = null;
  if (parent?.type === "VariableDeclarator" && parent.init === value) {
    target = parent.id;
  } else if (
    parent?.type === "AssignmentExpression" &&
    parent.operator === "=" &&
    parent.right === value
  ) {
    target = parent.left;
  }
  collectAliases(target, chain.names, context, aliases);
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
      const mutation = mutationFact(chain);
      if (mutation) mutations.push(mutation);
    }
    collectAliasReference(chain, context, aliases);
    const holder = arrayHolder(valueParent(reference.identifier), context);
    if (holder) holders.push(holder);
  }
  const result = { writes, aliases, mutations, holders };
  facts.set(variable, result);
  return result;
}

function containedArrayWritten(
  variable,
  path,
  context,
  { base, shallowOnly, minIndex, includeNestedRows, skipRootReorder },
) {
  return referenceFacts(variable, context).holders.some(({ variable: holder, key }) =>
    propertyBlocked(
      holder,
      [key, ...path],
      context,
      new Set(),
      false,
      shallowOnly,
      { remaining: 64 },
      minIndex,
      [key, ...base],
      2,
      includeNestedRows,
      skipRootReorder,
    ),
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
  minWriteDepth = 0,
  includeNestedRows = false,
  skipRootReorder = false,
) {
  if (!variable || seen.has(variable)) return false;
  if (budget.remaining <= 0) return true;
  budget.remaining -= 1;
  const next = new Set(seen).add(variable);
  const { writes, aliases, mutations } = referenceFacts(variable, context);
  if (
    arrayPath &&
    mutations.some((mutation) =>
      mutationMatches(mutation, arrayPath, includeNestedRows, skipRootReorder),
    )
  ) {
    return true;
  }
  if (
    writes.some(
      ({ path: written, rebinding }) =>
        written.length >= minWriteDepth &&
        (!isAlias || !rebinding) &&
        writeBlocks(written, path, shallowOnly, minIndex, arrayPath),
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
          complete ? minIndex : null,
          complete ? aliasArrayBase(arrayPath, prefix, includeNestedRows) : null,
          complete ? Math.max(0, minWriteDepth - prefix.length) : 0,
          includeNestedRows,
          skipRootReorder && complete && arrayPath && prefix.length <= arrayPath.length,
        )),
  );
}

function arrayPropertyBlocked(
  variable,
  path,
  context,
  {
    base = [],
    shallowOnly = false,
    minIndex = null,
    includeNestedRows = false,
    skipRootReorder = false,
  } = {},
) {
  if (skipRootReorder)
    path = pathAfterArrayMove(path, base, variable, (source) => referenceFacts(source, context));
  if (
    variable &&
    containedArrayWritten(variable, path, context, {
      base,
      shallowOnly,
      minIndex,
      includeNestedRows,
      skipRootReorder,
    })
  )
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
    0,
    includeNestedRows,
    skipRootReorder,
  );
}

module.exports = { arrayPropertyBlocked, propertyBlocked };
