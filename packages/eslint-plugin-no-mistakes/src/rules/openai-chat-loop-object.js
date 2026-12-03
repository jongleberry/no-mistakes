"use strict";

const { bindingOrigin, singleLiteralObject } = require("./openai-chat-match");
const { markCommonDefaults, walkPattern } = require("./openai-chat-pattern");
const { OTHER, SDK, UNKNOWN } = require("./openai-chat-path");

function emitLiteralRows(pattern, values, tools) {
  if (values.length < 2) return false;
  const sources = values.map((value) => singleLiteralObject([value], tools.context));
  if (!sources.some(Boolean)) return false;
  const findings = new Map();
  for (const [index, value] of values.entries()) {
    const { segments, status } = bindingOrigin([value], tools);
    const reported = new Set();
    walkPattern(pattern, segments, status, sources[index], {
      ...tools,
      defaultStates: new WeakMap(),
      emit(node, kind, origin) {
        if (origin === OTHER || kind === "none" || reported.has(node)) return;
        reported.add(node);
        const finding = findings.get(node) ?? { rows: 0, definite: true };
        finding.rows += 1;
        finding.definite &&= origin === SDK && kind === "violation";
        findings.set(node, finding);
      },
    });
  }
  for (const [node, { rows, definite }] of findings) {
    const allDefinite = definite && rows === values.length;
    tools.emit(node, allDefinite ? "violation" : "hole", allDefinite ? SDK : UNKNOWN);
  }
  return true;
}

function collectObjectBinding(pattern, values, tools, bindings) {
  markCommonDefaults(pattern, values, tools.context, tools.defaultStates);
  if (emitLiteralRows(pattern, values, tools)) return;
  const origin = bindingOrigin(values, tools);
  const source = singleLiteralObject(values, tools.context);
  if (origin.status !== OTHER || source) bindings.push({ pattern, ...origin, source });
}

module.exports = { collectObjectBinding };
