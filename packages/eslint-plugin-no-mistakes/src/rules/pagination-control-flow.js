"use strict";

function containsNode(outer, node) {
  return outer !== null && outer.range[0] <= node.range[0] && node.range[1] <= outer.range[1];
}

function scopeOwner(node) {
  let current = node;
  while (current && current.type !== "Program" && !/Function/.test(current.type)) {
    current = current.parent;
  }
  return current;
}

function isLoop(node) {
  return /^(For|ForIn|ForOf|While|DoWhile)Statement$/.test(node.type);
}

function hasStatement(node, type) {
  if (!node || typeof node.type !== "string" || /Function/.test(node.type)) return false;
  if (node.type === type) return true;
  return Object.keys(node).some((key) => {
    if (key === "parent") return false;
    const value = node[key];
    return Array.isArray(value)
      ? value.some((child) => hasStatement(child, type))
      : hasStatement(value, type);
  });
}

function catchingTry(exit) {
  const owner = scopeOwner(exit);
  for (let node = exit.parent; node && node !== owner; node = node.parent) {
    if (node.type === "TryStatement" && node.handler !== null && containsNode(node.block, exit)) {
      return node;
    }
  }
  return null;
}

function innermostLoop(node) {
  const owner = scopeOwner(node);
  for (let current = node.parent; current && current !== owner; current = current.parent) {
    if (isLoop(current)) return current;
  }
  return null;
}

function sharedLoops(exit, target) {
  const owner = scopeOwner(exit);
  const loops = new Set();
  for (let node = exit.parent; node && node !== owner; node = node.parent) {
    if (isLoop(node)) loops.add(node);
  }
  const shared = [];
  for (let node = target.parent; node && node !== owner; node = node.parent) {
    if (loops.has(node)) shared.push(node);
  }
  return shared;
}

function jumpTargetEscapes(jump, root) {
  for (let current = jump.parent; current; current = current.parent) {
    if (jump.label !== null) {
      if (current.type === "LabeledStatement" && current.label.name === jump.label.name) {
        return false;
      }
    } else if (
      jump.type === "BreakStatement" &&
      (isLoop(current) || current.type === "SwitchStatement")
    ) {
      return false;
    } else if (jump.type === "ContinueStatement" && isLoop(current)) {
      return false;
    }
    if (current === root) return true;
  }
  return true;
}

// Only a jump whose loop, switch, or label destination lies outside the subtree can leave
// that subtree pending through a finally. Nested functions have independent control flow.
function jumpEscapesSubtree(root, boundary = root) {
  if (!root || typeof root.type !== "string" || /Function/.test(root.type)) return false;
  if (root.type === "BreakStatement" || root.type === "ContinueStatement") {
    return jumpTargetEscapes(root, boundary);
  }
  return Object.keys(root).some((key) => {
    if (key === "parent") return false;
    const value = root[key];
    return Array.isArray(value)
      ? value.some((child) => jumpEscapesSubtree(child, boundary))
      : jumpEscapesSubtree(value, boundary);
  });
}

// A jump inside a handler can leave toward the comparison even when a later return or throw
// makes the handler look abrupt. Jump destinations are subtle inside nested loops, switches,
// and try/finally composition, so any direct jump keeps the growth rather than risking a miss.
function jumpMayReachTarget(clause) {
  return hasStatement(clause, "BreakStatement") || hasStatement(clause, "ContinueStatement");
}

module.exports = {
  catchingTry,
  containsNode,
  hasStatement,
  isLoop,
  jumpEscapesSubtree,
  jumpMayReachTarget,
  innermostLoop,
  scopeOwner,
  sharedLoops,
};
