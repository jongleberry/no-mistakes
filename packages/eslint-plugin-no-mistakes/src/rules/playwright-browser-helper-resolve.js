"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { createDeclarations } = require("./async-source-declarations");
const { createImportedSources } = require("./async-source-store");
const { literalString } = require("./module-mock-helpers");

const DECLARATION_FILE = /\.d\.[cm]?ts$/;

function memberDisplayName(member) {
  const key =
    !member.computed && member.property.type === "Identifier"
      ? member.property.name
      : literalString(member.property);
  return `${unwrapExpression(member.object).name}.${key}`;
}

function createHelperCalleeResolver(rootContext, sourceFacts) {
  let activeOwner = rootContext;

  function getSources() {
    if (activeOwner.sourceCode.parserServices?.program?.getCompilerOptions().noResolve) {
      return null;
    }
    if (sourceFacts.sources === null) {
      sourceFacts.sources = createImportedSources(rootContext) || false;
    }
    return sourceFacts.sources || null;
  }

  const declarations = createDeclarations({
    resolve(specifier, filename) {
      return getSources()?.resolve(specifier, filename) ?? null;
    },
    load(filename) {
      if (DECLARATION_FILE.test(filename)) return null;
      return getSources()?.load(filename) ?? null;
    },
  });

  return function resolveCalleeTarget(node, ownerContext) {
    node = unwrapExpression(node);
    if (isFunction(node)) {
      return { fn: node, context: ownerContext, displayName: node.id?.name || "<anonymous>" };
    }
    if (node?.type !== "Identifier" && node?.type !== "MemberExpression") return null;
    const previous = activeOwner;
    activeOwner = ownerContext;
    try {
      const resolved = declarations.callable(node, ownerContext, undefined, true);
      if (!resolved) return null;
      const displayName = node.type === "Identifier" ? node.name : memberDisplayName(node);
      return { fn: resolved.node, context: resolved.context, displayName };
    } finally {
      activeOwner = previous;
    }
  };
}

module.exports = { createHelperCalleeResolver };
