"use strict";

const { unwrapExpression } = require("./async-ast");
const { expandSelectorAlias } = require("./required-call-selector-aliases");
const { logicalCall } = require("./module-mock-helpers");
const { matchesAny } = require("./async-patterns");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { staticPropertyName } = require("./imported-call-options");
const { bindingIdentifier, hasLocalBinding } = require("./no-global-fetch-outside-helper-bindings");
const { compileCallSelectors, matchesReceiver } = require("./required-call-selector-compile");
const {
  identifierMatches,
  resolveLocalCalleeNames,
  resolveReceiver,
  staticMemberName,
} = require("./required-call-selector-match");

const GLOBAL_ROOTS = new Set(["globalThis", "window", "self", "global"]);

function createCallSelectors(context, options) {
  const compiled = compileCallSelectors(options);
  const globalAliases = new Map();
  const memberAliases = new Map();
  const needsWalk = compiled.globals.length > 0 || compiled.members.length > 0;
  const hasTargets = needsWalk || compiled.locals.length > 0 || compiled.identifiers.length > 0;

  function isGlobalRoot(node) {
    const current = unwrapExpression(node);
    return (
      current?.type === "Identifier" &&
      GLOBAL_ROOTS.has(current.name) &&
      !hasLocalBinding(current, context)
    );
  }

  function recordDeclarator(node) {
    if (!node.init || node.id?.type !== "ObjectPattern") return;
    const globalRoot = isGlobalRoot(node.init);
    const receiver = resolveReceiver(node.init);
    if (!globalRoot && !receiver) return;
    for (const property of node.id.properties) {
      if (property.type !== "Property" || property.value.type === "AssignmentPattern") continue;
      const name = staticPropertyName(property);
      const binding = bindingIdentifier(property.value);
      if (!name || !binding || isReassigned(binding, context)) continue;
      const variable = resolveVariable(binding, context);
      if (
        globalRoot &&
        compiled.globals.some((target) => matchesAny(name, target.globalNamePatterns))
      ) {
        globalAliases.set(variable, name);
      }
      if (
        receiver &&
        compiled.members.some(
          (target) =>
            matchesAny(name, target.calleeNamePatterns) &&
            matchesReceiver(receiver, target.receiverPatterns),
        )
      ) {
        memberAliases.set(variable, { receiver, calleeName: name });
      }
    }
  }

  function walk(node) {
    if (!node?.type) return;
    if (node.type === "VariableDeclarator") recordDeclarator(node);
    for (const key of context.sourceCode.visitorKeys[node.type] || []) {
      const value = node[key];
      if (Array.isArray(value)) {
        for (const child of value) walk(child);
      } else walk(value);
    }
  }

  function pushGlobals(callee, found) {
    if (callee?.type === "Identifier") {
      const variable = resolveVariable(callee, context);
      const aliased = variable && globalAliases.get(variable);
      const name = aliased || (!hasLocalBinding(callee, context) ? callee.name : null);
      if (!name) return;
      for (const target of compiled.globals) {
        if (!matchesAny(name, target.globalNamePatterns)) continue;
        found.push({ target, resolved: { source: "global", calleeName: name } });
      }
      return;
    }
    const name = staticMemberName(callee);
    if (!name || !isGlobalRoot(callee.object)) return;
    for (const target of compiled.globals) {
      if (!matchesAny(name, target.globalNamePatterns)) continue;
      found.push({ target, resolved: { source: "global", calleeName: name } });
    }
  }

  function pushLocals(callee, found) {
    if (compiled.locals.length === 0) return;
    const names = resolveLocalCalleeNames(callee, context);
    if (!names) return;
    for (const target of compiled.locals) {
      const matched = names.find((name) => matchesAny(name, target.localNamePatterns));
      if (!matched) continue;
      found.push({ target, resolved: { source: "local", calleeName: matched } });
    }
  }

  function pushMembers(callee, found) {
    if (callee?.type === "Identifier") {
      const variable = resolveVariable(callee, context);
      const aliased = variable && memberAliases.get(variable);
      if (!aliased) return;
      for (const target of compiled.members) {
        if (
          !matchesAny(aliased.calleeName, target.calleeNamePatterns) ||
          !matchesReceiver(aliased.receiver, target.receiverPatterns)
        ) {
          continue;
        }
        found.push({
          target,
          resolved: { source: aliased.receiver.source, calleeName: aliased.calleeName },
        });
      }
      return;
    }
    const terminal = staticMemberName(callee);
    const receiver = terminal ? resolveReceiver(callee.object) : null;
    if (!terminal || !receiver) return;
    for (const target of compiled.members) {
      if (
        !matchesAny(terminal, target.calleeNamePatterns) ||
        !matchesReceiver(receiver, target.receiverPatterns)
      ) {
        continue;
      }
      found.push({ target, resolved: { source: receiver.source, calleeName: terminal } });
    }
  }

  return {
    hasTargets,
    identifierMatches: (node) => identifierMatches(node, compiled.identifiers),
    record(program) {
      if (!needsWalk) return;
      walk(program);
    },
    matches(node) {
      if (!hasTargets) return [];
      const collect = (callee, args) => {
        const found = [];
        pushGlobals(callee, found);
        pushLocals(callee, found);
        pushMembers(callee, found);
        if (!found.length) {
          const expanded = expandSelectorAlias(callee, context, (candidate, asReceiver) => {
            const literal = [];
            pushGlobals(candidate, literal);
            pushLocals(candidate, literal);
            pushMembers(candidate, literal);
            const receiver = asReceiver ? resolveReceiver(candidate) : null;
            return (
              literal.length > 0 ||
              Boolean(
                receiver &&
                compiled.members.some((target) =>
                  matchesReceiver(receiver, target.receiverPatterns),
                ),
              )
            );
          });
          if (expanded) {
            pushGlobals(expanded, found);
            pushLocals(expanded, found);
            pushMembers(expanded, found);
          }
        }
        return found.map((match) => ({ ...match, arguments: args }));
      };
      const direct = collect(unwrapExpression(node.callee), node.arguments);
      if (direct.length) return direct;
      const invoked = logicalCall(node, (callee) => collect(callee, []).length > 0, true);
      if (!invoked) return [];
      return collect(unwrapExpression(invoked.callee), invoked.arguments);
    },
  };
}

module.exports = { createCallSelectors };
