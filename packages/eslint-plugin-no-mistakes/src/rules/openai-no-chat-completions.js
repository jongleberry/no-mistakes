"use strict";

const { isFunction, isTransparentExpression, unwrapExpression } = require("./async-ast");
const { ruleSuppression } = require("../rule-suppression");
const { forOfBindings } = require("./openai-chat-for-of");
const { bindingPattern, elementOrigin, nestedObjectPatterns } = require("./openai-chat-iterable");
const {
  markDefinedDefaults,
  markForOfDefaults,
  uncertainDefaultTools,
  walkPattern,
} = require("./openai-chat-pattern");
const { objectPath } = require("./openai-chat-object");
const { arrayIndex } = require("./openai-chat-array");
const { OTHER, SDK, UNKNOWN, classify, pathOf } = require("./openai-chat-origin");
const {
  matchKind,
  matchesUncertainChain,
  patternMayMatch,
  segmentsMayMatch,
} = require("./openai-chat-match");

const DEFAULT_CHAIN = ["chat", "completions"];

const schema = [
  {
    type: "object",
    additionalProperties: false,
    required: ["modules"],
    properties: {
      modules: {
        type: "array",
        minItems: 1,
        maxItems: 32,
        uniqueItems: true,
        items: { type: "string", minLength: 1, maxLength: 256, pattern: "^\\S+$" },
      },
      chain: {
        type: "array",
        minItems: 1,
        maxItems: 8,
        items: { type: "string", minLength: 1, maxLength: 64 },
      },
      message: { type: "string", pattern: "\\S", maxLength: 400 },
    },
  },
];

function anchor(node) {
  let current = node;
  for (;;) {
    let parent = current.parent;
    while (parent && isTransparentExpression(parent)) parent = parent.parent;
    const unwrapped = unwrapExpression(current);
    const object = parent?.type === "MemberExpression" ? unwrapExpression(parent.object) : null;
    const callee =
      parent?.type === "CallExpression" || parent?.type === "NewExpression"
        ? unwrapExpression(parent.callee)
        : null;
    // `create().then()` reads the return value. Stop so the chain itself reports.
    if (object && object === unwrapped) {
      if (unwrapped?.type === "CallExpression" || unwrapped?.type === "NewExpression")
        return current;
      current = parent;
      continue;
    }
    if (callee && callee === unwrapped) {
      // `.bind()()` is the inner call's result. Stop on that call.
      if (unwrapped.type === "CallExpression" || unwrapped.type === "NewExpression") return current;
      current = parent;
      continue;
    }
    return current;
  }
}

function combine(node, context, modules, peeled = pathOf(node, context, true)) {
  const seen = new Set();
  const origin = classify(peeled.root, context, modules, seen);
  if (origin.status === SDK) {
    return { status: SDK, segments: origin.segments.concat(peeled.segments) };
  }
  if (peeled.segments.length > 0 && (origin.status === OTHER || peeled.segments.some(arrayIndex))) {
    const member = objectPath(peeled.root, peeled.segments, seen, { context, modules, classify });
    if (member) return member;
  }
  return { ...origin, segments: origin.segments.concat(peeled.segments) };
}

module.exports = {
  meta: {
    type: "problem",
    docs: {
      description: "reject a configured SDK's chat.completions chain in favor of the Responses API",
      recommended: false,
    },
    schema,
    messages: {
      chatCompletions: "{{message}}",
      unanalyzable:
        "Could not tell whether this value comes from the configured SDK, so `{{chain}}` was not checked.",
    },
  },
  create(context) {
    const options = context.options[0] || {};
    const modules = new Set(
      (options.modules || []).filter((source) =>
        /^(?:@[^\s/\\:#]+\/[^\s/\\:#]+|[^\s./\\:#][^\s/\\:#]*)$/.test(source),
      ),
    );
    if (modules.size === 0) return {};
    const chain = options.chain || DEFAULT_CHAIN;
    const chainText = chain.join(".");
    const message =
      options.message ||
      (chain.length === 2 && chainText === "chat.completions"
        ? "Use the Responses API (responses.create) instead of chat.completions."
        : `Remove the prohibited ${chainText} access or use the project's approved alternative.`);
    const suppressed = ruleSuppression(context, "openai-no-chat-completions");
    const reported = new WeakSet();

    function emit(node, kind, status) {
      if (suppressed(node) || reported.has(node) || status === OTHER || kind === "none") return;
      reported.add(node);
      if (status === SDK && kind === "violation") {
        context.report({ node, messageId: "chatCompletions", data: { message } });
        return;
      }
      context.report({ node, messageId: "unanalyzable", data: { chain: chainText } });
    }

    function consider(node) {
      if (anchor(node) !== node) return;
      const peeled = pathOf(node, context, true);
      if (!segmentsMayMatch(peeled.segments, chain)) return;
      const combined = combine(node, context, modules, peeled);
      const kind = matchKind(combined.segments, chain);
      if (
        kind === "none" &&
        combined.status === UNKNOWN &&
        matchesUncertainChain(combined, chain)
      ) {
        emit(node, "hole", UNKNOWN);
        return;
      }
      emit(node, kind, combined.status);
    }

    const defaultStates = new WeakMap();
    const tools = { chain, emit, context, modules, classify, combine, defaultStates };

    function walk(pattern, segments, status, source = null) {
      walkPattern(pattern, segments, status, source, tools);
    }

    function checkBinding(id, receiver, patternTools = tools) {
      const pattern = bindingPattern(id);
      if (!pattern || !patternMayMatch(pattern, chain)) return;
      const isArray = pattern.type === "ArrayPattern";
      const origin = isArray
        ? elementOrigin(receiver, context, modules, new Set(), classify)
        : combine(receiver, context, modules, pathOf(receiver, context, false));
      if (isArray) markDefinedDefaults(pattern, receiver, context, defaultStates);
      if (isArray ? origin.status === OTHER : matchKind(origin.segments, chain) !== "none") return;
      walkPattern(pattern, origin.segments, origin.status, receiver, patternTools);
    }

    function isParameter(node) {
      return isFunction(node.parent) && node.parent.params.includes(node);
    }

    // A parameter's default is not the receiver: callers can pass the SDK.
    function checkParameters(fn) {
      for (const param of fn.params) {
        for (const pattern of nestedObjectPatterns(param)) walk(pattern, [], UNKNOWN);
      }
    }

    return {
      MemberExpression: consider,
      CallExpression: consider,
      NewExpression: consider,
      VariableDeclarator(node) {
        if (node.init) checkBinding(node.id, node.init);
      },
      ForOfStatement(node) {
        const left = node.left;
        const leftPattern = bindingPattern(
          left?.type === "VariableDeclaration" ? left.declarations[0]?.id : left,
        );
        if (!leftPattern || !patternMayMatch(leftPattern, chain)) return;
        markForOfDefaults(leftPattern, node.right, context, defaultStates);
        const bindings = forOfBindings(node, tools);
        for (const binding of bindings) {
          walkPattern(binding.pattern, binding.segments, binding.status, binding.source, {
            ...tools,
            selectedPathsChecked: binding.selectedPathsChecked,
          });
        }
      },
      AssignmentExpression(node) {
        if (node.operator === "=") checkBinding(node.left, node.right);
      },
      AssignmentPattern(node) {
        const state = defaultStates.get(node);
        if (isParameter(node) || state === "defined") return;
        checkBinding(
          node.left,
          node.right,
          state === "uncertain" ? uncertainDefaultTools(tools) : tools,
        );
      },
      CatchClause(node) {
        for (const pattern of nestedObjectPatterns(node.param)) walk(pattern, [], UNKNOWN);
      },
      FunctionDeclaration: checkParameters,
      FunctionExpression: checkParameters,
      ArrowFunctionExpression: checkParameters,
    };
  },
};
