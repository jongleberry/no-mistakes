"use strict";

const { options, rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const {
  excludesUndefined,
  getExpressionType,
  getTypeContext,
  isAlwaysTruthy,
  isDiscardedPlaywrightLocator,
  isUncheckedIndexedAccess,
} = require("./test-no-unfailable-assertion-types");
const {
  isSameValueAssertion,
  parseAssertion,
} = require("./test-no-unfailable-assertion-assertions");
const {
  isRenderContainer,
  nullReturningQueryName,
  throwingQueryName,
} = require("./test-no-unfailable-assertion-queries");
const { findDefinedThenDeref } = require("./test-no-unfailable-assertion-deref");
const { createThrowingQuerySuggestion } = require("./test-no-unfailable-assertion-autofix");
const {
  DEFAULT_SEVERITIES,
  RULE_META,
  isDefinedCheck,
  isThrowingQueryMatcher,
  isTruthyCheck,
  nullQueryMessageData,
} = require("./test-no-unfailable-assertion-meta");
const { findValueShapeDiagnostic } = require("./test-no-unfailable-assertion-shapes");
const oxlint = require("./test-no-unfailable-assertion-oxlint");

const RULE_ID = "test-no-unfailable-assertion";

function createFileState(context, onMissingTypeServices) {
  const config = options(context);
  const severities = { ...DEFAULT_SEVERITIES, ...config.severities };
  const reportMode = config.report || "all";
  const suppressed = ruleSuppression(context, RULE_ID, { requireReason: true });
  const typeCtx = getTypeContext(context);
  const reportedAssertions = new Set();
  const jestDomCache = { fileOrSetup: config.jestDomSetup ?? null };

  function isEnabled(code) {
    const severity = severities[code];
    return severity !== "off" && (reportMode === "all" || reportMode === severity);
  }

  oxlint.maybeNotifyMissingTypeServices(typeCtx, isEnabled, onMissingTypeServices);

  function report(node, messageId, extra = {}, suggestion = null) {
    if (suppressed(node)) return false;
    const prefix = severities[messageId] === "advisory" ? "[advisory] " : "";
    const descriptor = { node, messageId, data: { prefix, ...extra } };
    if (suggestion) descriptor.suggest = [suggestion];
    context.report(descriptor);
    return true;
  }

  return { typeCtx, reportedAssertions, jestDomCache, isEnabled, report };
}

function createVisitor(context, state = {}) {
  const { typeCtx, reportedAssertions, jestDomCache, isEnabled, report } = state;

  function checkStatements(statements) {
    if (!isEnabled("defined-then-deref") || !Array.isArray(statements)) return;
    for (const node of findDefinedThenDeref(statements, context, reportedAssertions)) {
      report(node, "defined-then-deref");
    }
  }

  function typeMessage(assertion) {
    if (!assertion.knownExpect || !typeCtx?.strictNullChecks) return null;
    if (assertion.asyncModifier === "resolves") return null;
    const definedCheck = isDefinedCheck(assertion) && isEnabled("defined-by-type");
    const truthyCheck = isTruthyCheck(assertion) && isEnabled("truthy-by-type");
    if (
      (!definedCheck && !truthyCheck) ||
      isUncheckedIndexedAccess(assertion.actual, context, typeCtx)
    )
      return null;

    const type = getExpressionType(assertion.actual, typeCtx, false);
    if (!type) return null;
    if (definedCheck && excludesUndefined(type, typeCtx.checker, typeCtx.ts)) {
      return "defined-by-type";
    }
    if (truthyCheck && isAlwaysTruthy(type, typeCtx.checker, typeCtx.ts)) {
      return "truthy-by-type";
    }
    return null;
  }

  return {
    CallExpression(node) {
      const assertion = parseAssertion(node, context, isEnabled("unanalyzable"));
      if (!assertion) return;

      if (
        assertion.knownExpect &&
        isEnabled("same-value") &&
        isSameValueAssertion(assertion, context)
      ) {
        reportedAssertions.add(node);
        report(node, "same-value");
        return;
      }

      if (assertion.asyncModifier === "rejects") return;

      if (assertion.knownExpect) {
        const valueShape = findValueShapeDiagnostic(assertion, context, isEnabled);
        if (valueShape) {
          reportedAssertions.add(node);
          report(node, valueShape.messageId, valueShape.extra);
          return;
        }
      }

      const queryMatcher = isThrowingQueryMatcher(assertion);
      const containerMatcher =
        (!assertion.negated && assertion.matcher === "toBeInTheDocument") || queryMatcher;
      if (
        !assertion.asyncModifier &&
        containerMatcher &&
        assertion.knownExpect &&
        isEnabled("render-container-in-document") &&
        isRenderContainer(assertion.actual, context)
      ) {
        reportedAssertions.add(node);
        report(node, "render-container-in-document");
        return;
      }

      const nullQuery =
        !assertion.asyncModifier && isDefinedCheck(assertion) && assertion.knownExpect
          ? nullReturningQueryName(assertion.actual, context)
          : null;
      if (nullQuery && isEnabled("null-returning-query")) {
        if (typeCtx?.strictNullChecks) {
          const type = getExpressionType(assertion.actual, typeCtx, false);
          if (type && !excludesUndefined(type, typeCtx.checker, typeCtx.ts)) return;
        }
        reportedAssertions.add(node);
        report(node, "null-returning-query", nullQueryMessageData(nullQuery));
        return;
      }

      const query = queryMatcher ? throwingQueryName(assertion.actual, context) : null;
      if (query && assertion.knownExpect && isEnabled("throwing-query")) {
        reportedAssertions.add(node);
        const suggestion = createThrowingQuerySuggestion(
          node,
          assertion,
          query,
          context,
          jestDomCache,
        );
        report(node, "throwing-query", { query }, suggestion);
        return;
      }

      const diagnostic = typeMessage(assertion);
      if (diagnostic) {
        reportedAssertions.add(node);
        report(node, diagnostic);
        return;
      }

      if (
        queryMatcher &&
        isEnabled("unanalyzable") &&
        ((!assertion.knownExpect && query) || throwingQueryName(assertion.actual, context, true))
      ) {
        reportedAssertions.add(node);
        report(node, "unanalyzable");
      }
    },
    ExpressionStatement(node) {
      if (
        isEnabled("discarded-locator") &&
        typeCtx &&
        isDiscardedPlaywrightLocator(node, typeCtx)
      ) {
        report(node, "discarded-locator");
      }
    },
    "Program:exit"(node) {
      checkStatements(node.body);
    },
    "BlockStatement:exit"(node) {
      checkStatements(node.body);
    },
    "SwitchCase:exit"(node) {
      checkStatements(node.consequent);
    },
  };
}

module.exports = oxlint.attachOxlintCreateOnce(
  rule(RULE_META, (context) => createVisitor(context, createFileState(context))),
  createVisitor,
  createFileState,
);
