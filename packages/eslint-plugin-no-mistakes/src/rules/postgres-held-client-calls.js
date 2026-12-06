"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { globalFetch } = require("./postgres-held-client-bindings");
const { returnsPool } = require("./postgres-held-client-returns");

function currentClassify(node, context, env, seen) {
  return require("./postgres-held-client-classify").classify(node, context, env, seen);
}

function calleeName(node) {
  const callee = unwrapExpression(node);
  if (callee?.type === "Identifier") return callee.name;
  if (callee?.type === "MemberExpression") return memberPropertyName(callee);
  return null;
}

function classifyCall(node, context, env, seen) {
  const callee = unwrapExpression(node.callee);
  if (!callee) return { kind: "unknown", reason: "call" };
  if (callee.type === "MemberExpression" && memberPropertyName(callee) === "connect") {
    const receiver = currentClassify(callee.object, context, env, seen);
    if (receiver.kind === "pool") return { kind: "postgres-client" };
    if (receiver.kind === "unknown") return { kind: "unknown", reason: "connect" };
    if (receiver.kind === "external") {
      return { kind: "external", module: receiver.module, name: "connect" };
    }
    return { kind: "other" };
  }
  const name = calleeName(callee);
  if (name && env.poolFactories.has(name)) return { kind: "pool", key: node, variable: null, name };
  if (callee.type === "Identifier" && globalFetch(callee, context)) {
    return { kind: "external", module: null, name: "fetch" };
  }
  if (callee.type === "Identifier") {
    const target = currentClassify(callee, context, env, seen);
    if (target.kind === "local-function") {
      const produced = returnsPool(target.fn, context, env);
      if (!produced) return { kind: "unknown", reason: "local-call" };
      if (produced.kind === "param") {
        const prefix = node.arguments?.slice(0, produced.index + 1) ?? [];
        const argument = node.arguments?.[produced.index];
        if (!argument || prefix.some((item) => item.type === "SpreadElement")) {
          return { kind: "unknown", reason: "local-call" };
        }
        return currentClassify(argument, context, env, seen);
      }
      if (produced.kind !== "pool" || produced.fresh || !produced.variable) {
        return produced.kind === "pool" ? { kind: "pool", key: node, variable: null } : produced;
      }
      return {
        kind: "pool",
        key: produced.key ?? produced.variable,
        variable: produced.variable,
        name: produced.name,
      };
    }
    if (target.kind === "foreign" || target.kind === "external") return target;
    if (
      target.kind === "other" ||
      target.kind === "postgres" ||
      target.kind === "postgres-constructor" ||
      target.kind === "postgres-client" ||
      target.kind === "held-client"
    ) {
      return { kind: "other" };
    }
    return { kind: "unknown", reason: "call" };
  }
  if (callee.type === "MemberExpression") {
    const object = currentClassify(callee.object, context, env, seen);
    if (object.kind === "foreign") return { kind: "foreign" };
    if (object.kind === "external") {
      return { kind: "external", module: object.module, name: memberPropertyName(callee) };
    }
    if (object.kind === "unknown") return { kind: "unknown", reason: "member-call" };
    return { kind: "other" };
  }
  return { kind: "unknown", reason: "call" };
}

function propertyKey(property) {
  if (property.key?.type === "Identifier") return property.key.name;
  if (property.key?.type === "Literal" && typeof property.key.value === "string") {
    return property.key.value;
  }
  return null;
}

function isAssignmentTarget(node) {
  let child = node;
  let parent = child?.parent;
  while (parent) {
    if (
      (parent.type === "AssignmentPattern" && parent.left === child) ||
      (parent.type === "RestElement" && parent.argument === child) ||
      parent.type === "ObjectPattern" ||
      parent.type === "ArrayPattern"
    ) {
      child = parent;
    } else if (
      parent.type === "Property" &&
      parent.value === child &&
      parent.parent?.type === "ObjectPattern"
    ) {
      child = parent.parent;
    } else {
      return (
        (parent.type === "AssignmentExpression" && parent.left === child) ||
        ((parent.type === "ForInStatement" || parent.type === "ForOfStatement") &&
          parent.left === child)
      );
    }
    parent = child.parent;
  }
  return false;
}

function hasMemberWrite(variable, name) {
  return variable.references.some((reference) => {
    const member = reference.identifier?.parent;
    if (member?.type !== "MemberExpression" || member.object !== reference.identifier) return false;
    const written =
      isAssignmentTarget(member) ||
      (member.parent?.type === "UpdateExpression" && member.parent.argument === member) ||
      (member.parent?.type === "UnaryExpression" && member.parent.operator === "delete");
    if (!written) return false;
    const prop = memberPropertyName(member);
    return prop === null || prop === name;
  });
}

function objectLiteral(object, name, context, seen) {
  let literal = unwrapExpression(object);
  const walked = new Set();
  while (literal?.type === "Identifier") {
    const variable = resolveVariable(literal, context);
    if (!variable || walked.has(variable) || variable.defs.length !== 1) return null;
    walked.add(variable);
    if (hasMemberWrite(variable, name)) return "mutated";
    if (
      variable.references.some((ref) => ref.isWrite() && !ref.init && ref.identifier !== literal)
    ) {
      return "mutated";
    }
    const definition = variable.defs[0];
    if (definition.type !== "Variable" || definition.node?.id?.type !== "Identifier") return null;
    seen.add(variable);
    literal = unwrapExpression(definition.node.init);
  }
  return literal;
}

function localObjectProperty(object, name, context, seen) {
  const literal = objectLiteral(object, name, context, seen);
  if (literal === "mutated") return { mutated: true };
  if (literal?.type !== "ObjectExpression") return null;
  let found = null;
  for (const property of literal.properties ?? []) {
    if (property?.type !== "Property" || property.computed || property.kind !== "init") {
      return { uncertain: true };
    }
    if (propertyKey(property) !== name) continue;
    if (found) return { uncertain: true };
    found = property.value;
  }
  return found ? { value: found } : null;
}

function localProperty(object, name, context, env, seen) {
  const found = localObjectProperty(object, name, context, seen);
  if (!found) return null;
  if (found.mutated || found.uncertain) return { kind: "unknown", reason: "member" };
  const kind = currentClassify(found.value, context, env, seen);
  return kind.kind === "pool" || kind.kind === "unknown" ? kind : null;
}

function classifyMember(node, context, env, seen) {
  const name = memberPropertyName(node);
  if (!name) return { kind: "unknown", reason: "computed" };
  const object = currentClassify(node.object, context, env, seen);
  if (object.kind === "external") return { kind: "external", module: object.module, name };
  if (object.kind === "foreign") return { kind: "foreign" };
  if (object.kind === "unknown") return { kind: "unknown", reason: "member" };
  if (name === "Pool" && (object.kind === "postgres" || object.kind === "postgres-constructor")) {
    return { kind: "postgres-constructor", name: "Pool" };
  }
  if (object.kind === "other") {
    return localProperty(node.object, name, context, env, seen) ?? { kind: "other" };
  }
  return { kind: "other" };
}

module.exports = { calleeName, classifyCall, classifyMember, localObjectProperty };
