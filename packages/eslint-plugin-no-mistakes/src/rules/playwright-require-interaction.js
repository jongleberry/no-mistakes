"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const {
  classifyCall,
  collectTags,
  createResolver,
  hookApplies,
  optedOut,
} = require("./playwright-require-interaction-api");
const { mergeEffects, scanCallback } = require("./playwright-require-interaction-scan");

const RULE_ID = "playwright-require-interaction";
const DEFAULT_ALLOW_TAGS = ["@smoke"];

module.exports = rule(
  {
    type: "problem",
    docs: {
      description: "require a user action in Playwright tests that navigate",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          allowTags: {
            type: "array",
            items: { type: "string" },
            uniqueItems: true,
          },
        },
      },
    ],
    messages: {
      missingAction:
        "This test navigates with page.goto but does not perform a user action. Add a click, fill, or other user action, or tag the test to opt out.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, RULE_ID);
    const allow = allowTags(context);
    const calls = [];

    return {
      CallExpression(node) {
        calls.push(node);
      },
      "Program:exit"() {
        const resolveApi = createResolver(context);
        const tests = [];
        const describes = [];
        const hooks = [];
        for (const call of calls) {
          const info = classifyCall(call, resolveApi, context);
          if (!info) continue;
          info.tags = info.kind === "hook" ? new Set() : collectTags(call, context);
          if (info.kind === "test") tests.push(info);
          else if (info.kind === "describe") describes.push(info);
          else hooks.push(info);
        }
        const cache = new Map();
        for (const test of tests) {
          if (optedOut(test, describes, allow) || suppressed(test.node)) continue;
          const effects = effectsFor(test, hooks, describes, cache, context);
          if (effects.navigates && !effects.acts && !effects.opaque) {
            context.report({ node: test.node, messageId: "missingAction" });
          }
        }
      },
    };
  },
);

function allowTags(context) {
  const option = context.options[0] ?? {};
  const list = Object.hasOwn(option, "allowTags") ? option.allowTags : DEFAULT_ALLOW_TAGS;
  return new Set(
    Array.isArray(list) ? list.filter((tag) => typeof tag === "string") : DEFAULT_ALLOW_TAGS,
  );
}

function effectsFor(test, hooks, describes, cache, context) {
  const parts = [cached(cache, test.fn, context)];
  for (const hook of hooks) {
    if (!hookApplies(hook, test, describes)) continue;
    parts.push(
      hook.opaque
        ? { navigates: false, acts: false, opaque: true }
        : cached(cache, hook.fn, context),
    );
  }
  return mergeEffects(parts);
}

function cached(cache, fn, context) {
  let effects = cache.get(fn);
  if (!effects) {
    effects = scanCallback(fn, context);
    cache.set(fn, effects);
  }
  return effects;
}
