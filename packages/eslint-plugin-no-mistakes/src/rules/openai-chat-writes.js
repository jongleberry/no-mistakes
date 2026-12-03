"use strict";

const {
  blocksProperty,
  indexWrites,
  mutationFact,
  mutationMatches,
  pathAfterArrayMove,
  writesMatchingPrefix,
} = require("./openai-chat-write-mutation");
const {
  aliasArrayBase,
  aliasValueParent,
  assignedWrite,
  arrayHolder,
  collectAliases,
  memberChain,
  valueParent,
  writeBlocks,
} = require("./openai-chat-write-target");

const referenceFactsByContext = new WeakMap();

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
    const write = assignedWrite(chain);
    if (write) writes.push(write);
    else {
      const mutation = mutationFact(chain);
      if (mutation) mutations.push(mutation);
    }
    collectAliasReference(chain, context, aliases);
    const holder = arrayHolder(valueParent(reference.identifier), context);
    if (holder) holders.push(holder);
  }
  const result = { writes: indexWrites(writes), aliases, mutations, holders };
  facts.set(variable, result);
  return result;
}

function containedArrayWritten(
  variable,
  path,
  context,
  { base, shallowOnly, minIndex, includeNestedRows, skipReorderOnly },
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
      skipReorderOnly,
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
  skipReorderOnly = false,
) {
  if (!variable || seen.has(variable)) return false;
  if (budget.remaining <= 0) return true;
  budget.remaining -= 1;
  const next = new Set(seen).add(variable);
  const { writes, aliases, mutations } = referenceFacts(variable, context);
  if (
    arrayPath &&
    mutations.some((mutation) =>
      mutationMatches(mutation, arrayPath, includeNestedRows, skipReorderOnly),
    )
  ) {
    return true;
  }
  if (
    writesMatchingPrefix(writes, path, minIndex).some(
      ({ path: written, rebinding, numericUpdate }) =>
        written.length >= minWriteDepth &&
        (!budget.ignoreNumericUpdates || !numericUpdate) &&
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
          skipReorderOnly && complete,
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
    skipReorderOnly = false,
    externalIndexStart = base.length,
  } = {},
) {
  if (skipReorderOnly) {
    path = pathAfterArrayMove(path, externalIndexStart, base.length, variable, (source) =>
      referenceFacts(source, context),
    );
    base = path.slice(0, base.length);
  }
  if (
    variable &&
    containedArrayWritten(variable, path, context, {
      base,
      shallowOnly,
      minIndex,
      includeNestedRows,
      skipReorderOnly,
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
    skipReorderOnly,
  );
}

function externalPropertyBlocked(variable, path, context) {
  return propertyBlocked(variable, path, context, new Set(), false, false, {
    remaining: 64,
    ignoreNumericUpdates: true,
  });
}

module.exports = { arrayPropertyBlocked, externalPropertyBlocked, propertyBlocked };
