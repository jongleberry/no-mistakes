"use strict";

const { appliedStatus } = require("./react-nullish-substitutions");
const { computedKey, keyName, typeAnnotation } = require("../react-node-types");

function memberName(member, facts) {
  return member.computed ? computedKey(member.key, facts.context) : keyName(member.key);
}

// An index signature, or a computed key that the rule cannot read, may stand for any prop.
function hidesKey(member, facts) {
  return member.type === "TSIndexSignature" || (member.key && memberName(member, facts) == null);
}

// Props of an object type or an interface body. Methods declare a prop only in the reading
// that adds proven findings, so the other reading keeps its results.
function literalProps(type, facts, substitutions) {
  const props = new Set();
  const unresolved = new Set();
  const declared = new Set();
  for (const member of type.members) {
    const getter = member.type === "TSMethodSignature" && member.kind === "get";
    const method = member.type === "TSMethodSignature" && !getter;
    if (member.type !== "TSPropertySignature" && !getter && !(method && facts.libraryTypes))
      continue;
    const name = memberName(member, facts);
    if (name == null) continue;
    declared.add(name);
    if (method) continue;
    const annotation = getter
      ? typeAnnotation({ typeAnnotation: member.returnType })
      : typeAnnotation(member);
    const status = appliedStatus(annotation, facts, substitutions);
    if (status === "yes") props.add(name);
    else if (status === "unresolved") unresolved.add(name);
  }
  return { props, unresolved, declared, open: type.members.some((item) => hidesKey(item, facts)) };
}

module.exports = { literalProps };
