"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { isFunction, unwrapExpression, unwrapTransparentParent } = require("./async-ast");
const {
  isReassigned,
  resolveVariable,
  stableConstInitializer,
} = require("./async-target-bindings");
const {
  bindingResolver,
  isFilesystemMock,
  NATIVE_MOCK,
} = require("./test-no-fixed-temp-paths-bindings");
const { createPathResolver, normalizeFixtureDirs } = require("./test-no-config-mirror-paths");
const {
  changesWorkingDirectory,
  effectiveExemptionScope,
  enclosingSuiteChain,
  isExemptInScope,
  pathVariable,
  recordScopePath,
} = require("./test-no-config-mirror-scopes");
const { classifyExpectCall, writePathArgument } = require("./test-no-config-mirror-sinks");
const { hasSharedUrlInput } = require("./test-no-config-mirror-containers");
const { collectExecutedArguments } = require("./test-no-config-mirror-execution");
const { collectSources, isReadCall } = require("./test-no-config-mirror-sources");
const { analyzeSourceUsage } = require("./test-no-config-mirror-flow");

const RULE_NAME = "test-no-config-mirror-assertion";
const TEST_FILE_PATTERN = /\.(?:test|spec)\.[cm]?[jt]sx?$/;

const EXTRA_MODULES = ["fs-extra", "yaml", "js-yaml", "url", "util", "process"];
const MOCK_EXTRA_MODULES = new Set(["fs-extra"]);

function buildConfiguredParsers(parsers) {
  const extraModules = new Set(EXTRA_MODULES);
  const parserBindings = new Set();
  for (const item of parsers ?? []) {
    extraModules.add(item.module);
    parserBindings.add(item.name === "default" ? item.module : `${item.module}.${item.name}`);
  }
  return { extraModules, parserBindings };
}

module.exports = rule(
  {
    type: "problem",
    docs: {
      description:
        "disallow tests that read a tracked non-fixture file only to assert literals in its text",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        properties: {
          fixtureDirs: { type: "array", items: { type: "string", minLength: 1 } },
          parsers: {
            type: "array",
            items: {
              type: "object",
              properties: {
                module: { type: "string", minLength: 1 },
                name: { type: "string", minLength: 1 },
              },
              required: ["module", "name"],
              additionalProperties: false,
            },
          },
        },
        additionalProperties: false,
      },
    ],
    messages: {
      configMirror:
        "Avoid asserting literal values read from a tracked repository file. Delete this mirror test, enforce the invariant with a static rule, or assert a cross-file contract instead.",
    },
  },
  (context) => {
    if (!TEST_FILE_PATTERN.test(context.filename)) return {};
    const option = context.options[0] ?? {};
    const fixtureDirs = normalizeFixtureDirs(option.fixtureDirs);
    const { extraModules, parserBindings } = buildConfiguredParsers(option.parsers);
    const suppressed = ruleSuppression(context, RULE_NAME, { requireReason: true });
    const resolve = bindingResolver(context, extraModules);
    const { resolvePath, resolveExecutedPath, executionText } = createPathResolver(
      context,
      resolve,
      fixtureDirs,
    );

    let filesystemMock = null;
    let cwdMayChange = false;
    const promisifiedVars = new Set();
    const helperCandidates = [];
    const calls = [];
    const expectMap = new Map();
    const exemptPaths = new Map();
    function usesUrlWithoutMutation(identifier) {
      const node = unwrapTransparentParent(identifier);
      const call = node.parent;
      if (call?.type !== "CallExpression") return false;
      const binding = resolve(call.callee);
      return (
        writePathArgument(call, binding) === node ||
        (call.arguments[0] === node &&
          (binding === "url.fileURLToPath" || isReadCall(call, resolve, promisifiedVars, context)))
      );
    }

    const unstablePath = (node) =>
      hasSharedUrlInput(node, context, resolve, usesUrlWithoutMutation);
    const stableCwdPath = (path) => !cwdMayChange || path?.anchor === "fileDir" || path?.fixedRoot;

    function recordExemption(scope, arg, path, allowVariable = true) {
      if (!stableCwdPath(path)) return;
      const variable = allowVariable ? pathVariable(arg, context) : null;
      if (!unstablePath(arg)) {
        recordScopePath(exemptPaths, scope, path, variable);
      } else if (
        variable &&
        path?.kind === "repo" &&
        !path.urlObject &&
        stableConstInitializer(unwrapExpression(arg), context, new Set())
      ) {
        recordScopePath(exemptPaths, scope, null, variable);
      }
    }

    function collectExemptions() {
      for (const node of calls) {
        const binding = resolve(node.callee);
        const scope = effectiveExemptionScope(node, context);
        const writeArg = writePathArgument(node, binding);
        if (writeArg) recordExemption(scope, writeArg, resolvePath(writeArg));
        collectExecutedArguments(node, binding, context, executionText, (arg, cwd) => {
          const path = resolveExecutedPath(arg, cwd, unstablePath(cwd));
          recordExemption(scope, arg, path, cwd === undefined || path?.absolute === true);
        });
      }
    }

    return {
      VariableDeclarator(node) {
        if (node.id.type !== "Identifier" || !node.init) return;
        const init = unwrapExpression(node.init);
        if (
          init?.type === "CallExpression" &&
          resolve(init.callee) === "util.promisify" &&
          resolve(init.arguments[0]) === "fs.readFile" &&
          !isReassigned(node.id, context)
        ) {
          promisifiedVars.add(resolveVariable(node.id, context));
        } else if (isFunction(init)) {
          helperCandidates.push({ id: node.id, fn: init });
        }
      },
      FunctionDeclaration(node) {
        if (node.id) helperCandidates.push({ id: node.id, fn: node });
      },
      CallExpression(node) {
        if (filesystemMock && filesystemMock !== NATIVE_MOCK) return;
        const binding = resolve(node.callee);
        if (isFilesystemMock(node, binding, MOCK_EXTRA_MODULES)) {
          filesystemMock = binding;
          return;
        }
        if (!filesystemMock) calls.push(node);
        if (!cwdMayChange) cwdMayChange = changesWorkingDirectory(node, binding, context);
        const classified = classifyExpectCall(node, context);
        if (classified) expectMap.set(classified.expectCall, classified);
      },
      "Program:exit"() {
        if (filesystemMock && filesystemMock !== NATIVE_MOCK) return;
        collectExemptions();
        const sources = collectSources({
          calls,
          helperCandidates,
          resolve,
          resolvePath,
          unstablePath,
          stableCwdPath,
          promisifiedVars,
          parserBindings,
          context,
        });
        const exemptTest = (block, source) =>
          isExemptInScope(exemptPaths, enclosingSuiteChain(block ?? source.node), source);
        for (const source of sources) {
          for (const finding of analyzeSourceUsage({
            source,
            context,
            resolve,
            configuredParsers: parserBindings,
            expectMap,
            exemptTest,
          })) {
            if (suppressed(finding.node) || suppressed(source.node) || suppressed(source.stmt)) {
              continue;
            }
            context.report({ node: finding.node, messageId: "configMirror" });
          }
        }
      },
    };
  },
);
