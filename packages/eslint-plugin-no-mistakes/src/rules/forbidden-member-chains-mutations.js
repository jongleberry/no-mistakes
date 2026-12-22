"use strict";

const { unwrapExpression } = require("./async-ast");
const { disposition, expressionInfo, unwrap } = require("./forbidden-member-chains-match");
const {
  collectObjectAssignAliases,
  isObjectAssignCallee,
  staticPropKey,
} = require("./forbidden-member-chains-object-assign");
const { logicalCall } = require("./module-mock-helpers");

function bestKind(a, b) {
  if (a === "match" || b === "match") return "match";
  if (a === "unanalyzable" || b === "unanalyzable") return "unanalyzable";
  return null;
}

function collectWriteTargets(node, out) {
  const target = unwrap(node);
  if (!target) return;
  if (target.type === "MemberExpression") {
    out.push(target);
    return;
  }
  if (target.type === "AssignmentPattern") {
    collectWriteTargets(target.left, out);
    return;
  }
  if (target.type === "RestElement") {
    collectWriteTargets(target.argument, out);
    return;
  }
  if (target.type === "ArrayPattern") {
    for (const element of target.elements) {
      if (element) collectWriteTargets(element, out);
    }
    return;
  }
  if (target.type === "ObjectPattern") {
    for (const prop of target.properties) {
      if (prop.type === "Property") collectWriteTargets(prop.value, out);
      else if (prop.type === "RestElement") collectWriteTargets(prop.argument, out);
    }
  }
}

function mutationVisitors({ chains, context, suppressed, info, resolveName }) {
  const reported = new WeakMap();
  let assignAliases = new Set();

  function emit(node, chain, kind, container) {
    if (suppressed(node) || (container && suppressed(container))) return;
    let seen = reported.get(node);
    if (seen?.has(chain)) return;
    if (!seen) {
      seen = new Set();
      reported.set(node, seen);
    }
    seen.add(chain);
    if (kind === "match") {
      context.report({ node, messageId: "forbiddenChain", data: { message: chain.message } });
      return;
    }
    context.report({
      node,
      messageId: "unanalyzable",
      data: { path: chain.path, message: chain.message },
    });
  }

  function checkMutatedMember(member, container) {
    const selfInfo = info(member);
    const objInfo = expressionInfo(member.object, info);
    for (const chain of chains) {
      const kind = bestKind(disposition(selfInfo, chain), disposition(objInfo, chain));
      if (kind) emit(member, chain, kind, container);
    }
  }

  function checkWriteTarget(target, container) {
    const members = [];
    collectWriteTargets(target, members);
    for (const member of members) checkMutatedMember(member, container);
  }

  function checkObjectAssign(callNode, args) {
    if (!Array.isArray(args) || args.length < 2 || args[0]?.type === "SpreadElement") return;
    const targetInfo = expressionInfo(args[0], info);
    if (!targetInfo) return;
    for (const chain of chains) {
      let kind = disposition(targetInfo, chain);
      if (kind !== "match") {
        for (const source of args.slice(1)) {
          const obj = unwrapExpression(source);
          if (obj?.type !== "ObjectExpression") continue;
          for (const prop of obj.properties) {
            if (prop.type !== "Property") continue;
            const extended = {
              segments: targetInfo.segments.concat(staticPropKey(prop, resolveName)),
              rooted: targetInfo.rooted,
            };
            kind = bestKind(kind, disposition(extended, chain));
          }
        }
      }
      if (kind) emit(callNode, chain, kind, null);
    }
  }

  return {
    Program(node) {
      assignAliases = collectObjectAssignAliases(node, context, resolveName);
    },
    AssignmentExpression(node) {
      checkWriteTarget(node.left, node);
    },
    UpdateExpression(node) {
      const arg = unwrap(node.argument);
      if (arg?.type === "MemberExpression") checkMutatedMember(arg, node);
    },
    UnaryExpression(node) {
      if (node.operator !== "delete") return;
      const arg = unwrap(node.argument);
      if (arg?.type === "MemberExpression") checkMutatedMember(arg, node);
    },
    ForInStatement(node) {
      if (node.left.type !== "VariableDeclaration") checkWriteTarget(node.left, node);
    },
    ForOfStatement(node) {
      if (node.left.type !== "VariableDeclaration") checkWriteTarget(node.left, node);
    },
    CallExpression(node) {
      if (isObjectAssignCallee(node.callee, context, resolveName, assignAliases)) {
        checkObjectAssign(node, node.arguments);
        return;
      }
      const forwarded = logicalCall(
        node,
        (candidate) => isObjectAssignCallee(candidate, context, resolveName, assignAliases),
        true,
      );
      if (
        forwarded &&
        isObjectAssignCallee(forwarded.callee, context, resolveName, assignAliases)
      ) {
        checkObjectAssign(node, forwarded.arguments);
      }
    },
  };
}

module.exports = { mutationVisitors };
