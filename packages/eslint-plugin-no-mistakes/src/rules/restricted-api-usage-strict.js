"use strict";

const { unwrapSequence } = require("./async-ast");
const { memberPropertyName } = require("./async-target-bindings");
const {
  invoked,
  isReference,
  isTypePosition,
  isWriteTarget,
} = require("./restricted-api-usage-positions");

const KEYS = ["reference", "declaration", "property", "destructure", "construct"];

function compile(target) {
  const out = {};
  for (const kind of KEYS) {
    const pattern = target[`${kind}NamePattern`];
    out[kind] = pattern ? new RegExp(pattern) : null;
  }
  return out;
}

function findingMessage(target, name, rewrite) {
  return (target.message || `Restricted API '${name}'. Use an allowed API instead.`) + rewrite;
}

function rememberFinding(seen, node, message) {
  let messages = seen.get(node);
  if (!messages) {
    messages = new Set();
    seen.set(node, messages);
  }
  if (messages.has(message)) return false;
  messages.add(message);
  return true;
}

function mergeVisitors(...visitors) {
  const merged = {};
  for (const visitor of visitors) {
    for (const [key, handler] of Object.entries(visitor)) {
      const previous = merged[key];
      merged[key] = previous
        ? (node) => {
            previous(node);
            handler(node);
          }
        : handler;
    }
  }
  return merged;
}

function strictVisitors(targets, report) {
  const compiled = targets.map((target) => [target, compile(target)]);
  function check(kind, node, name, accept = () => true) {
    if (name === null) return;
    for (const [target, patterns] of compiled) {
      if (patterns[kind]?.test(name) && accept(target)) report(node, target, name);
    }
  }
  function declaration(node) {
    if (node.id?.type === "Identifier") check("declaration", node.id, node.id.name);
  }
  function key(node) {
    check("property", node, memberPropertyName({ property: node.key, computed: node.computed }));
  }
  function reference(node, name) {
    if (isWriteTarget(node) || isTypePosition(node) || invoked(node)) return;
    check("reference", node, name);
  }
  function typeMember(node) {
    const name = memberPropertyName({ property: node.key, computed: node.computed });
    check("property", node, name, (target) => target.includeTypeMembers);
  }
  return {
    TSPropertySignature: typeMember,
    TSMethodSignature: typeMember,
    Identifier(node) {
      if (isReference(node)) reference(node, node.name);
    },
    MemberExpression(node) {
      reference(node, memberPropertyName(node));
    },
    FunctionDeclaration: declaration,
    ClassDeclaration: declaration,
    VariableDeclarator: declaration,
    MethodDefinition: key,
    PropertyDefinition: key,
    Property(node) {
      const kind = node.parent.type === "ObjectPattern" ? "destructure" : "property";
      check(kind, node, memberPropertyName({ property: node.key, computed: node.computed }));
    },
    NewExpression(node) {
      const callee = unwrapSequence(node.callee);
      const name =
        callee.type === "Identifier"
          ? callee.name
          : callee.type === "MemberExpression"
            ? memberPropertyName(callee)
            : null;
      const spread = node.arguments.some((argument) => argument.type === "SpreadElement");
      check("construct", node, name, (target) => {
        const count = target.constructArgumentCount;
        return count === undefined || (!spread && node.arguments.length === count);
      });
    },
  };
}

module.exports = { findingMessage, mergeVisitors, rememberFinding, strictVisitors };
