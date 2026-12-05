"use strict";

const { isFunction } = require("./async-ast");
const { normal } = require("./postgres-held-client-join");

function execClass(node, held, state) {
  const { execExpression, execFunction } = require("./postgres-held-client-walk");
  const { execList } = require("./postgres-held-client-statements");
  let current = node.superClass ? execExpression(node.superClass, held, state) : held;
  for (const member of node.body?.body ?? []) {
    if (!member || current.mode !== "normal") break;
    if (member.computed && member.key) {
      current = execExpression(member.key, current, state);
      if (current.mode !== "normal") break;
    }
    if (member.type === "StaticBlock") {
      current = execList(member.body, current, state);
      continue;
    }
    if (isFunction(member.value)) {
      execFunction(member.value, normal(new Map()), state);
      continue;
    }
    if (member.static === true && member.value) {
      current = execExpression(member.value, current, state);
      continue;
    }
    if (member.value) execExpression(member.value, normal(new Map()), state);
  }
  return current;
}

module.exports = { execClass };
