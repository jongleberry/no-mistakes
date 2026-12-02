"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { resolveModuleBinding } = require("./module-binding");
const { objectPath } = require("./openai-chat-object");
const { OTHER, SDK, merge, other, pathOf, sdk, unknown } = require("./openai-chat-path");

function classifyNew(node, context, modules, seen, tools) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node) return unknown();
  const local = tools.localCallable(node, context);
  if (local?.kind === "function") return tools.functionResult(local.node, context, modules, seen);
  if (local?.kind === "class") return tools.classOrigin(local.node, context, modules, seen);
  if (node.type === "ConditionalExpression" || node.type === "LogicalExpression") {
    const left = node.type === "ConditionalExpression" ? node.consequent : node.left;
    const right = node.type === "ConditionalExpression" ? node.alternate : node.right;
    return merge(
      classifyNew(left, context, modules, seen, tools),
      classifyNew(right, context, modules, seen, tools),
    );
  }
  if (node.type === "AssignmentExpression") {
    return node.operator === "="
      ? classifyNew(node.right, context, modules, seen, tools)
      : unknown();
  }
  if (node.type === "MemberExpression") {
    const peeled = pathOf(node, context, false);
    const origin = tools.classify(peeled.root, context, modules, seen);
    if (origin.status === SDK) return sdk();
    if (origin.status === OTHER && peeled.segments.length > 0) {
      let fromLeaf = false;
      const member = objectPath(
        peeled.root,
        peeled.segments,
        context,
        modules,
        seen,
        tools.classify,
        (leaf, ...a) => {
          fromLeaf = true;
          return classifyNew(leaf, ...a, tools);
        },
      );
      if (member) return member.status === SDK && !fromLeaf ? sdk() : member;
    }
    return origin.status === OTHER ? other() : unknown();
  }
  if (node.type === "Identifier") {
    const variable = resolveVariable(node, context);
    if (
      variable &&
      !seen.has(variable) &&
      variable.defs.length === 1 &&
      !isReassigned(node, context) &&
      variable.defs[0].type === "Variable" &&
      variable.defs[0].node?.id?.type === "Identifier" &&
      !resolveModuleBinding(node, context)
    ) {
      return classifyNew(
        variable.defs[0].node.init,
        context,
        modules,
        new Set(seen).add(variable),
        tools,
      );
    }
  }
  const origin = tools.classify(node, context, modules, seen);
  if (origin.status === SDK) return sdk();
  return origin.status === OTHER ? other() : unknown();
}

module.exports = { classifyNew };
