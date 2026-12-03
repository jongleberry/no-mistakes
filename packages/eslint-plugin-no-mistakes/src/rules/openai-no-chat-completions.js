"use strict";

const { isTransparentExpression, unwrapExpression } = require("./async-ast");
const { ruleSuppression } = require("../rule-suppression");
const {
  bindingPattern,
  elementOrigin,
  forOfBinding,
  nestedObjectPatterns,
} = require("./openai-chat-iterable");
const { markDefinedDefaults, markForOfDefaults, walkPattern } = require("./openai-chat-pattern");
const { objectPath } = require("./openai-chat-object");
const { OTHER, SDK, UNKNOWN, classify, pathOf } = require("./openai-chat-origin");
const {
  matchKind,
  missingHead,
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
        items: { type: "string", minLength: 1, maxLength: 256 },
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
  if (origin.status === OTHER && peeled.segments.length > 0) {
    const member = objectPath(peeled.root, peeled.segments, context, modules, seen, classify);
    if (member) return member;
  }
  return { status: origin.status, segments: peeled.segments };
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
    const message =
      options.message || `Use the Responses API (responses.create) instead of ${chain.join(".")}.`;
    const suppressed = ruleSuppression(context, "openai-no-chat-completions");
    const reported = new WeakSet();
    const chainText = chain.join(".");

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
      if (kind === "none" && combined.status === UNKNOWN && missingHead(combined.segments, chain)) {
        emit(node, "hole", UNKNOWN);
        return;
      }
      emit(node, kind, combined.status);
    }

    const skippedDefaults = new WeakSet();
    const tools = { chain, emit, context, modules, classify, combine, skippedDefaults };

    function walk(pattern, segments, status, source = null) {
      walkPattern(pattern, segments, status, source, tools);
    }

    function checkPattern(pattern, receiver) {
      const combined = combine(receiver, context, modules);
      if (matchKind(combined.segments, chain) !== "none") return;
      walk(pattern, combined.segments, combined.status, receiver);
    }

    function checkBinding(id, receiver) {
      const pattern = bindingPattern(id);
      if (!pattern || !patternMayMatch(pattern, chain)) return;
      if (pattern.type === "ObjectPattern") return checkPattern(pattern, receiver);
      const origin = elementOrigin(receiver, context, modules, new Set(), classify);
      markDefinedDefaults(pattern, receiver, context, skippedDefaults);
      if (origin.status === OTHER) return;
      walk(pattern, origin.segments, origin.status, receiver);
    }

    function isParameter(node) {
      const parent = node.parent;
      return (
        (parent?.type === "FunctionDeclaration" ||
          parent?.type === "FunctionExpression" ||
          parent?.type === "ArrowFunctionExpression") &&
        parent.params.includes(node)
      );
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
        const pattern = bindingPattern(
          left?.type === "VariableDeclaration" ? left.declarations[0]?.id : left,
        );
        if (!pattern || !patternMayMatch(pattern, chain)) return;
        const binding = forOfBinding(node, context, modules, classify);
        if (!binding) return;
        markForOfDefaults(binding.pattern, node.right, context, skippedDefaults);
        if (binding.status === OTHER) return;
        walk(binding.pattern, binding.segments, binding.status);
      },
      AssignmentExpression(node) {
        if (node.operator !== "=") return;
        checkBinding(node.left, node.right);
      },
      AssignmentPattern(node) {
        if (isParameter(node) || skippedDefaults.has(node)) return;
        checkBinding(node.left, node.right);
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
