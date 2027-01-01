"use strict";

const { existsSync, readFileSync, statSync } = require("node:fs");
const { dirname, join, resolve } = require("node:path");
const { findContainingFunction } = require("./async-ast");
const { BUN } = require("./test-modules");
const { moduleMember } = require("./test-no-wall-time-assertions-bindings");
const { isExpectCallee, unwrap } = require("./test-message-expect");
const { hasAssertionCountCheck } = require("./test-no-unfailable-assertion-count");
const { immutableConstDef } = require("./test-no-unfailable-assertion-assertions");

const BLOCK_PARENTS = new Set(["Program", "BlockStatement", "StaticBlock", "SwitchCase"]);
const COMMENT_OR_STRING_RE =
  /"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|\/\/[^\r\n]*|\/\*[\s\S]*?\*\//g;
const JEST_DOM_REGISTER_MODULE =
  /^@testing-library\/jest-dom(?:\/(?:vitest|jest-globals|extend-expect))?$/;
const JEST_DOM_IMPORT_RE =
  /(?:from\s+|import\s+|require\s*\(\s*)["']@testing-library\/jest-dom(?:\/(?:vitest|jest-globals|extend-expect))?["']/;
const SETUP_FIELD_RE =
  /["']?(?:setupFiles|setupFilesAfterEnv)["']?\s*:\s*(\[[\s\S]*?\]|["'`][^"'`]+["'`])/g;
const QUOTED_STRING_RE = /["']([^"']+)["']/g;
const CONFIG_FILES = [
  "vitest.config.ts",
  "vitest.config.mts",
  "vitest.config.js",
  "vitest.config.mjs",
  "vitest.config.cjs",
  "vite.config.ts",
  "vite.config.mts",
  "vite.config.js",
  "vite.config.mjs",
  "jest.config.ts",
  "jest.config.js",
  "jest.config.mjs",
  "jest.config.cjs",
  "jest.config.json",
  "package.json",
];
const SETUP_EXTENSIONS = ["", ".ts", ".tsx", ".mts", ".js", ".mjs", ".cjs"];
const MULTI_QUERY_RE = /^(?:get|find)AllBy[A-Z]/;
const FIND_QUERY_RE = /^find(?:All)?By[A-Z]/;

function isRequireJestDom(node) {
  const expr = unwrap(node);
  return (
    expr?.type === "CallExpression" &&
    expr.callee.type === "Identifier" &&
    expr.callee.name === "require" &&
    expr.arguments[0]?.type === "Literal" &&
    typeof expr.arguments[0].value === "string" &&
    JEST_DOM_REGISTER_MODULE.test(expr.arguments[0].value)
  );
}

function hasJestDomInFile(sourceCode) {
  return sourceCode.ast.body.some(
    (stmt) =>
      (stmt.type === "ImportDeclaration" &&
        stmt.importKind !== "type" &&
        JEST_DOM_REGISTER_MODULE.test(stmt.source.value)) ||
      (stmt.type === "ExpressionStatement" && isRequireJestDom(stmt.expression)) ||
      (stmt.type === "VariableDeclaration" &&
        stmt.declarations.some((decl) => isRequireJestDom(decl.init))),
  );
}

function stripJsComments(source) {
  return source.replace(COMMENT_OR_STRING_RE, (match) => (match.startsWith("/") ? "" : match));
}

function extractSetupEntries(content) {
  const entries = [];
  for (const match of stripJsComments(content).matchAll(SETUP_FIELD_RE)) {
    for (const item of match[1].matchAll(QUOTED_STRING_RE)) entries.push(item[1]);
  }
  return entries;
}

function resolveSetupFile(configDir, entry) {
  const cleaned = entry.replace(/^<rootDir>[\\/]/, "");
  for (const ext of SETUP_EXTENSIONS) {
    const candidate = resolve(configDir, `${cleaned}${ext}`);
    if (existsSync(candidate) && statSync(candidate).isFile()) return candidate;
  }
  return null;
}

function hasJestDomImportInSource(source) {
  const sanitized = source.replace(COMMENT_OR_STRING_RE, (match) => {
    if (match.startsWith("/")) return "";
    return JEST_DOM_REGISTER_MODULE.test(match.slice(1, -1)) ? match : '""';
  });
  return JEST_DOM_IMPORT_RE.test(sanitized);
}

function hasJestDomInSetupFiles(filename) {
  if (!filename || filename === "<input>") return false;
  let dir = dirname(filename);
  for (let depth = 0; ; depth++) {
    let foundBoundary = false;
    for (const name of CONFIG_FILES) {
      const configPath = join(dir, name);
      if (!existsSync(configPath)) continue;
      foundBoundary = true;
      for (const entry of extractSetupEntries(readFileSync(configPath, "utf8"))) {
        if (JEST_DOM_REGISTER_MODULE.test(entry)) return true;
        const setupPath = resolveSetupFile(dir, entry);
        if (setupPath && hasJestDomImportInSource(readFileSync(setupPath, "utf8"))) {
          return true;
        }
      }
    }
    const parent = dirname(dir);
    if (foundBoundary || parent === dir || depth >= 5) return false;
    dir = parent;
  }
}

function isAwaitedQueryVar(node, context) {
  if (node.type !== "Identifier") return false;
  const decl = immutableConstDef(node, context);
  if (decl?.id.type !== "Identifier") return false;
  const init = unwrap(decl.init);
  return init.type === "AwaitExpression" || isAwaitedQueryVar(init, context);
}

const BUN_MODULES = new Set([BUN]);

function jestDomAvailable(callee, context, cache) {
  // A neighboring Jest or Vitest setup cannot establish matchers for Bun.
  if (
    isExpectCallee(callee, context, new Set(), BUN_MODULES, { allowGlobal: false }) ||
    moduleMember(unwrap(callee), context)?.source === BUN
  ) {
    return context.options[0]?.jestDomSetup ?? hasJestDomInFile(context.sourceCode);
  }
  cache.fileOrSetup ??=
    hasJestDomInFile(context.sourceCode) || hasJestDomInSetupFiles(context.filename);
  return cache.fileOrSetup;
}

function createThrowingQuerySuggestion(node, assertion, query, context, cache) {
  const isMulti = MULTI_QUERY_RE.test(query);
  const hasJestDom = !isMulti && jestDomAvailable(assertion.expectCall.callee, context, cache);
  const fix = createQueryEdit(node, assertion, query, context, cache, hasJestDom);
  return fix ? { messageId: hasJestDom ? "assertInDocument" : "removeAssertion", fix } : null;
}

function createQueryEdit(node, assertion, query, context, cache, hasJestDom) {
  const isFind = FIND_QUERY_RE.test(query);
  const outerAwait = node.parent?.type === "AwaitExpression" ? node.parent : null;
  const outerExpr = outerAwait || node;
  const inStatement = outerExpr.parent?.type === "ExpressionStatement";
  const actualUnwrapped = unwrap(assertion.actual);
  const directAwait = actualUnwrapped.type === "AwaitExpression";
  const directCall =
    actualUnwrapped.type === "CallExpression" ||
    (directAwait && unwrap(actualUnwrapped.argument).type === "CallExpression");
  const isAwaitedValue =
    directAwait || (!directCall && isAwaitedQueryVar(actualUnwrapped, context));
  const ownerFn = findContainingFunction(node);
  const inAsync = Boolean(ownerFn?.async && node.range[0] >= ownerFn.body.range[0]);

  const { sourceCode } = context;
  // The DOM rewrite keeps the expect call. Removal keeps only its argument.
  const preserved = hasJestDom ? assertion.expectCall : assertion.actual;
  const replaced = hasJestDom ? node : outerExpr;
  if (
    sourceCode
      .getCommentsInside(replaced)
      .some(({ range }) => range[0] < preserved.range[0] || range[1] > preserved.range[1])
  ) {
    return null;
  }
  const actualText = sourceCode.getText(assertion.actual);
  const awaitedActual =
    assertion.actual.type === "SequenceExpression" ? `(${actualText})` : actualText;

  if (hasJestDom) {
    if (sourceCode.getTokenAfter(assertion.expectCall)?.value === ")") return null;
    if (assertion.asyncModifier === "resolves") {
      if (!outerAwait && !inAsync) return null;
      const prefix = outerAwait ? "" : "await ";
      return (fixer) =>
        fixer.replaceText(
          node,
          `${prefix}${sourceCode.getText(assertion.expectCall)}.resolves.toBeInTheDocument()`,
        );
    }
    if (isFind && !isAwaitedValue) {
      if (!inAsync) return null;
      const before = sourceCode.text.slice(node.range[0], assertion.actual.range[0]);
      const after = sourceCode.text.slice(assertion.actual.range[1], assertion.expectCall.range[1]);
      return (fixer) =>
        fixer.replaceText(node, `${before}await ${awaitedActual}${after}.toBeInTheDocument()`);
    }
    return (fixer) =>
      fixer.replaceTextRange(
        [assertion.expectCall.range[1], node.range[1]],
        ".toBeInTheDocument()",
      );
  }

  if (!inStatement || !directCall || hasAssertionCountCheck(node, context, cache)) return null;
  if (isFind) {
    if (directAwait) return (fixer) => fixer.replaceText(outerExpr, awaitedActual);
    if (!outerAwait && !inAsync) return null;
    return (fixer) => fixer.replaceText(outerExpr, `await ${awaitedActual}`);
  }
  const replacement = outerAwait && !directAwait ? `await ${awaitedActual}` : awaitedActual;
  const prev = sourceCode.getTokenBefore(outerExpr);
  const needsSemicolon =
    replacement.startsWith("(") &&
    prev &&
    ![";", "{", "}"].includes(prev.value) &&
    BLOCK_PARENTS.has(outerExpr.parent.parent?.type);
  return (fixer) => fixer.replaceText(outerExpr, needsSemicolon ? `;${replacement}` : replacement);
}

module.exports = { createThrowingQuerySuggestion };
