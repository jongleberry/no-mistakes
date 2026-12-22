"use strict";
const { createTargetMatcher } = require("./async-targets");
const { createWrapperResolver } = require("./gh-api-wrappers");
const { ruleSuppression } = require("../rule-suppression");
const { createFactoryResolver, factorySchema } = require("./gh-api-factory");
const { inspectArgv, token } = require("./gh-api-argv");
const { createPromisifyResolver, resolveArrayArg } = require("./gh-api-promisify");

module.exports = {
  meta: {
    type: "problem",
    docs: {
      description: "require structured endpoint fields and explicit gh api methods",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        properties: {
          wrappers: {
            type: "array",
            maxItems: 64,
            items: {
              type: "object",
              properties: {
                callee: { type: "string", minLength: 1 },
                argumentPosition: { type: "integer", minimum: 1, maximum: 32 },
                includesApi: { type: "boolean" },
              },
              required: ["callee", "argumentPosition"],
              additionalProperties: false,
            },
          },
          factoryWrappers: factorySchema,
          endpointMessage: { type: "string", minLength: 1 },
          methodMessage: { type: "string", minLength: 1 },
        },
        additionalProperties: false,
      },
    ],
    messages: {
      endpointQuery: "{{message}}",
      missingMethod: "{{message}}",
    },
  },
  create(context) {
    const options = context.options[0] || {};
    const resolveWrapper = createWrapperResolver(context, options.wrappers || []);
    const resolveFactory = createFactoryResolver(context, options.factoryWrappers || []);
    const matcherContext = Object.create(context);
    Object.defineProperty(matcherContext, "options", {
      value: [
        {
          targets: [
            {
              sourceSpecifierPatterns: ["node:child_process", "child_process"],
              calleeNamePatterns: ["execFile", "execFileSync", "spawn", "spawnSync"],
            },
            {
              sourceSpecifierPatterns: ["execa"],
              calleeNamePatterns: ["execa", "execaSync", "default"],
            },
          ],
        },
      ],
    });
    const matcher = createTargetMatcher(matcherContext);
    const promisifyContext = Object.create(context);
    Object.defineProperty(promisifyContext, "options", {
      value: [
        {
          targets: [
            {
              sourceSpecifierPatterns: ["node:util", "util"],
              calleeNamePatterns: ["promisify"],
            },
          ],
        },
      ],
    });
    const promisifyMatcher = createTargetMatcher(promisifyContext);
    const resolvePromisified = createPromisifyResolver(context, matcher, promisifyMatcher);
    const suppressed = ruleSuppression(context, "gh-api-argument-safety");
    return {
      ...matcher.visitors,
      Program(node) {
        matcher.visitors.Program(node);
        promisifyMatcher.visitors.Program(node);
      },
      ImportDeclaration(node) {
        matcher.visitors.ImportDeclaration(node);
        promisifyMatcher.visitors.ImportDeclaration(node);
      },
      TSImportEqualsDeclaration(node) {
        matcher.visitors.TSImportEqualsDeclaration(node);
        promisifyMatcher.visitors.TSImportEqualsDeclaration(node);
      },
      VariableDeclarator(node) {
        matcher.visitors.VariableDeclarator(node);
        promisifyMatcher.visitors.VariableDeclarator(node);
      },
      CallExpression(node) {
        let array;
        let includesApi = true;
        const resolved = matcher.resolveCallTarget(node) || resolvePromisified(node);
        if (resolved && token(resolved.arguments[0]) === "gh") {
          array = resolveArrayArg(resolved.arguments[1], context);
        } else {
          const wrapped = resolveWrapper(node) || resolveFactory(node);
          if (!wrapped) return;
          const selected = wrapped.arguments[wrapped.wrapper.argumentPosition - 1];
          if (!selected) return;
          array = resolveArrayArg(selected, context);
          includesApi = wrapped.wrapper.includesApi !== false;
        }
        if (suppressed(node)) return;
        const result = inspectArgv(array, includesApi);
        if (!result) return;
        if (result.endpoint && !suppressed(result.endpoint))
          context.report({
            node: result.endpoint,
            messageId: "endpointQuery",
            data: {
              message:
                options.endpointMessage ||
                "Use structured -f/-F fields instead of an endpoint query string.",
            },
          });
        if (result.missingMethod)
          context.report({
            node,
            messageId: "missingMethod",
            data: {
              message:
                options.methodMessage ||
                "Set an explicit -X/--method when gh api uses field flags (for example -X GET).",
            },
          });
      },
    };
  },
};
