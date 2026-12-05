"use strict";

const { isFunction } = require("./async-ast");
const { normal } = require("./postgres-held-client-join");

function execClass(node, held, state) {
  const { execExpression, execFunction } = require("./postgres-held-client-walk");
  const { execList } = require("./postgres-held-client-statements");
  let current = node.superClass ? execExpression(node.superClass, held, state) : held;
  const members = node.body?.body ?? [];
  for (const member of members) {
    if (!member || current.mode !== "normal") break;
    if (member.computed && member.key) {
      current = execExpression(member.key, current, state);
    }
  }
  for (const member of members) {
    if (!member || current.mode !== "normal") break;
    if (member.type === "StaticBlock") {
      current = execList(member.body, current, state);
    } else if (member.static === true && member.value && !isFunction(member.value)) {
      current = execExpression(member.value, current, state);
    }
  }
  for (const member of members) {
    if (!member) continue;
    if (member.type !== "StaticBlock" && isFunction(member.value)) {
      execFunction(member.value, normal(new Map()), state);
    } else if (member.static !== true && member.value) {
      execExpression(member.value, normal(new Map()), state);
    }
  }
  return current;
}

module.exports = { execClass };
