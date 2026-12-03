"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { stableVariable } = require("./async-target-bindings");
const { bindingPattern, patternSegment } = require("./openai-chat-iterable");
const { bindingOrigin, singleLiteralObject } = require("./openai-chat-match");
const { markCommonDefaults, walkPattern } = require("./openai-chat-pattern");
const { MAX_DEPTH, OTHER, SDK, UNKNOWN, unknown } = require("./openai-chat-path");

const CONCRETE_NON_ARRAY = new Set([
  "Literal",
  "TemplateLiteral",
  "BinaryExpression",
  "UnaryExpression",
  "UpdateExpression",
  "ArrowFunctionExpression",
  "FunctionExpression",
]);

function isNonIterableLiteral(node) {
  if (CONCRETE_NON_ARRAY.has(node.type)) return true;
  if (node.type === "ObjectExpression") {
    return node.properties.every(
      (prop) =>
        prop.type === "Property" &&
        !prop.computed &&
        prop.key.name !== "__proto__" &&
        prop.key.value !== "__proto__",
    );
  }
  return (
    node.type === "ClassExpression" &&
    !node.superClass &&
    node.body.body.every(
      (member) =>
        member.type !== "StaticBlock" &&
        (!member.static ||
          (!member.computed &&
            (member.type !== "PropertyDefinition" ||
              !member.value ||
              member.value.type === "Literal"))),
    )
  );
}

function objectSelections(pattern, tools, depth = 0) {
  if (depth >= MAX_DEPTH) return [pattern];
  return pattern.properties.flatMap((property) => {
    const child = property.type === "Property" && bindingPattern(property.value);
    const name = child ? patternSegment(property, tools.context) : null;
    if (
      !child ||
      child.type !== "ObjectPattern" ||
      child.properties.length === 0 ||
      property.value.type === "AssignmentPattern" ||
      name == null ||
      name === tools.chain.at(-1)
    )
      return [{ ...pattern, properties: [property] }];
    return objectSelections(child, tools, depth + 1).map((nested) => ({
      ...pattern,
      properties: [{ ...property, value: nested }],
    }));
  });
}

function conditionalBindings(statement, source, pattern, tools, depth, forOfBindings) {
  if (depth >= MAX_DEPTH) return [{ pattern, ...unknown() }];
  let emitted = false;
  const defaults = [];
  for (const right of [source.consequent, source.alternate]) {
    const defaultStates = new Map();
    defaults.push(defaultStates);
    const probe = {
      ...tools,
      defaultStates,
      emit: () => {
        emitted = true;
      },
    };
    const choice = forOfBindings({ ...statement, right }, probe, depth + 1);
    for (const binding of choice) {
      walkPattern(binding.pattern, binding.segments, binding.status, binding.source, {
        ...probe,
        selectedPathsChecked: binding.selectedPathsChecked,
      });
    }
  }
  for (const node of new Set(defaults.flatMap((states) => [...states.keys()]))) {
    const first = defaults[0].get(node);
    const second = defaults[1].get(node);
    tools.defaultStates.set(node, first && first === second ? first : "uncertain");
  }
  if (emitted) return [{ pattern, ...unknown() }];
  return [];
}

function rowSource(value, context, depth = 0) {
  if (singleLiteralObject([value], context)) return value;
  const node = unwrapSequence(unwrapExpression(value));
  if (node?.type === "ConditionalExpression") return node;
  if (node?.type !== "Identifier" || depth >= MAX_DEPTH) return null;
  return rowSource(stableVariable(node, context)?.defs[0].node.init, context, depth + 1);
}

function emitLiteralRows(pattern, values, tools) {
  if (values.length < 2) return false;
  const sources = values.map((value) => rowSource(value, tools.context));
  if (!sources.some(Boolean)) return false;
  const findings = new Map();
  const defaults = new Map();
  for (const [index, value] of values.entries()) {
    const { segments, status } = bindingOrigin([value], tools);
    const reported = new Set();
    const rowDefaults = new Map();
    walkPattern(pattern, segments, status, sources[index], {
      ...tools,
      defaultStates: rowDefaults,
      trackMissingDefaults: true,
      emit(node, kind, origin) {
        if (origin === OTHER || kind === "none" || reported.has(node)) return;
        reported.add(node);
        const finding = findings.get(node) ?? { rows: 0, definite: true };
        finding.rows += 1;
        finding.definite &&= origin === SDK && kind === "violation";
        findings.set(node, finding);
      },
    });
    for (const [node, presence] of rowDefaults) {
      const state = defaults.get(node) ?? { rows: 0, presence };
      state.rows += 1;
      if (state.presence !== presence) state.presence = "uncertain";
      defaults.set(node, state);
    }
  }
  for (const [node, { rows, presence }] of defaults) {
    const state = rows === values.length ? presence : "uncertain";
    if (state === "missing") tools.defaultStates.delete(node);
    else tools.defaultStates.set(node, state);
  }
  for (const [node, { rows, definite }] of findings) {
    const allDefinite = definite && rows === values.length;
    tools.emit(node, allDefinite ? "violation" : "hole", allDefinite ? SDK : UNKNOWN);
  }
  return true;
}

function collectObjectBinding(pattern, values, tools, bindings) {
  markCommonDefaults(pattern, values, tools.context, tools.defaultStates);
  if (emitLiteralRows(pattern, values, { ...tools, selectedPathsChecked: true })) return;
  const origin = bindingOrigin(values, tools);
  const source = values.length === 1 ? rowSource(values[0], tools.context) : null;
  if (origin.status !== OTHER || source)
    bindings.push({ pattern, ...origin, source, selectedPathsChecked: true });
}

module.exports = {
  collectObjectBinding,
  conditionalBindings,
  isNonIterableLiteral,
  objectSelections,
};
