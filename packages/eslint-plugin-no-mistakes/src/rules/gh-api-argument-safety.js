"use strict";
const { createTargetMatcher } = require("./async-targets");
const { createWrapperResolver } = require("./gh-api-wrappers");
const { ruleSuppression } = require("../rule-suppression");
const { createFactoryResolver, factorySchema } = require("./gh-api-factory");
const { inspectArgv, token } = require("./gh-api-argv");
const {
  createPromisifyResolver,
  isWholeArgv,
  resolveArrayArg,
  unwrapToCallArg,
} = require("./gh-api-promisify");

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
          checkStandaloneArrays: { type: "boolean" },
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
    // Without custom entry points every launcher needs one of these literal
    // module sources. Escapes can hide a source, including in a template.
    const text = context.sourceCode.text;
    if (
      !options.wrappers?.length &&
      !options.factoryWrappers?.length &&
      !options.checkStandaloneArrays &&
      typeof text === "string" &&
      !/child_process|execa|\\/.test(text)
    )
      return {};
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
    function resolveLauncherCall(callNode) {
      const resolved = matcher.resolveCallTarget(callNode) || resolvePromisified(callNode);
      if (resolved && token(resolved.arguments[0]) === "gh") {
        const argNode = resolved.arguments[1];
        return argNode ? { argNode, includesApi: true } : null;
      }
      const wrapped = resolveWrapper(callNode) || resolveFactory(callNode);
      if (!wrapped) return null;
      const argNode = wrapped.arguments[wrapped.wrapper.argumentPosition - 1];
      if (!argNode) return null;
      return { argNode, includesApi: wrapped.wrapper.includesApi !== false };
    }
    function isLauncherArg(id) {
      const slot = unwrapToCallArg(id);
      return (
        slot.parent?.type === "CallExpression" && resolveLauncherCall(slot.parent)?.argNode === slot
      );
    }
    function checkArray(node, array, includesApi) {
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
      if (result.missingMethod && (node !== array || isWholeArgv(array, context)))
        context.report({
          node,
          messageId: "missingMethod",
          data: {
            message:
              options.methodMessage ||
              "Set an explicit -X/--method when gh api uses field flags (for example -X GET).",
          },
        });
    }
    // Inline arrays follow their call in traversal order, const initializers can precede it.
    // Give recognized calls priority even when their diagnostics are suppressed.
    const standalone = options.checkStandaloneArrays ? new Map() : null;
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
        const launch = resolveLauncherCall(node);
        if (!launch) return;
        const array = resolveArrayArg(launch.argNode, context, isLauncherArg);
        if (!array) return;
        standalone?.set(array, false);
        checkArray(node, array, launch.includesApi);
      },
      ...(standalone && {
        ArrayExpression(node) {
          if (!standalone.has(node) && token(node.elements[0]) === "api") {
            standalone.set(node, true);
          }
        },
        "Program:exit"() {
          for (const [array, pending] of standalone) {
            if (pending) checkArray(array, array, true);
          }
        },
      }),
    };
  },
};
