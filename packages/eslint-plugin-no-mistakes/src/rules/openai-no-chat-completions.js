"use strict";

const { isTransparentExpression, unwrapExpression } = require("./async-ast");
const { literalString } = require("./ast-property-name");
const { ruleSuppression } = require("../rule-suppression");
const { forOfBinding, nestedObjectPatterns } = require("./openai-chat-iterable");
const { OTHER, SDK, UNKNOWN, classify, constString, pathOf } = require("./openai-chat-origin");
const { isProperPrefix, matchKind, missingHead } = require("./openai-chat-match");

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

function objectPattern(node) {
  let current = node;
  while (current?.type === "AssignmentPattern") current = current.left;
  return current?.type === "ObjectPattern" ? current : null;
}

function patternSegment(prop, context) {
  if (!prop.computed) {
    if (prop.key.type === "Identifier") return prop.key.name;
    if (prop.key.type === "Literal" && typeof prop.key.value === "string")
      return String(prop.key.value);
    return undefined;
  }
  const property = unwrapExpression(prop.key);
  const literal = literalString(property);
  if (literal != null) return literal;
  if (
    property?.type === "Literal" &&
    (typeof property.value === "number" || typeof property.value === "boolean")
  ) {
    return String(property.value);
  }
  const resolved = constString(property, context);
  return resolved == null ? null : resolved;
}

function combine(node, context, modules) {
  const peeled = pathOf(node, context, true);
  const origin = classify(peeled.root, context, modules, new Set());
  if (origin.status === SDK) {
    return { status: SDK, segments: origin.segments.concat(peeled.segments) };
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
    const modules = new Set(options.modules || []);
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
      const combined = combine(node, context, modules);
      const kind = matchKind(combined.segments, chain);
      if (kind === "none" && combined.status === UNKNOWN && missingHead(combined.segments, chain)) {
        emit(node, "hole", UNKNOWN);
        return;
      }
      emit(node, kind, combined.status);
    }

    function walk(pattern, segments, status) {
      for (const prop of pattern.properties) {
        if (prop.type === "RestElement") {
          if (status !== OTHER && isProperPrefix(segments, chain)) emit(prop, "hole", status);
          continue;
        }
        const name = patternSegment(prop, context);
        if (name === undefined) continue;
        const next = segments.concat(name);
        const kind = matchKind(next, chain);
        if (kind === "none" && status === UNKNOWN && missingHead(next, chain)) {
          emit(prop, "hole", UNKNOWN);
        } else if (kind !== "none") emit(prop, kind, status);
        const nested = objectPattern(prop.value);
        if (nested && kind === "none") walk(nested, next, status);
      }
    }

    function checkPattern(pattern, receiver) {
      const combined = combine(receiver, context, modules);
      if (matchKind(combined.segments, chain) !== "none") return;
      walk(pattern, combined.segments, combined.status);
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
        const pattern = objectPattern(node.id);
        if (pattern && node.init) checkPattern(pattern, node.init);
      },
      ForOfStatement(node) {
        const binding = forOfBinding(node, context, modules, classify);
        if (binding) walk(binding.pattern, binding.segments, binding.status);
      },
      AssignmentExpression(node) {
        if (node.operator !== "=") return;
        const pattern = objectPattern(node.left);
        if (pattern) checkPattern(pattern, node.right);
      },
      AssignmentPattern(node) {
        if (isParameter(node)) return;
        const pattern = objectPattern(node.left);
        if (pattern) checkPattern(pattern, node.right);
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
