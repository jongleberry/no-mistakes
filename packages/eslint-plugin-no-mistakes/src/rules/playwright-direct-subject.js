"use strict";

const { mergeFramePaths, locatorSteps } = require("./playwright-frame-path");
const { LOCATOR_MATCHERS } = require("./playwright-locator-catalog");
const { resolveVariable } = require("./async-target-bindings");
const { assertionKind } = require("./playwright-registration");

const LOCATORS = new Set([
  "locator",
  "getByAltText",
  "getByLabel",
  "getByPlaceholder",
  "getByRole",
  "getByTestId",
  "getByText",
  "getByTitle",
  "filter",
  "first",
  "last",
  "nth",
]);
const SHARED_MATCHERS = new Set(["toHaveScreenshot", "toMatchAriaSnapshot"]);
const PAGE_MATCHERS = new Set(["toHaveTitle", "toHaveURL"]);

function member(node) {
  return node?.type === "MemberExpression" && !node.computed && !node.optional ? node : null;
}

function call(node) {
  return node?.type === "CallExpression" && !node.optional ? node : null;
}

function subject(node, page, context, path = { scopes: [[]] }) {
  if (node?.type === "Identifier" && resolveVariable(node, context) === page) return "page";
  const callee = member(call(node)?.callee);
  if (!callee) return null;
  const receiver = subject(callee.object, page, context, path);
  const { scopes } = path;
  if (!receiver) return null;
  const method = callee.property.name;
  const scope = scopes.at(-1);
  if (method === "frameLocator" || (method === "contentFrame" && receiver === "locator")) {
    if (method === "frameLocator") scope.push(...locatorSteps("locator", node.arguments));
    scopes.push([]);
    return "frame";
  }
  if (receiver === "frame" && ["first", "last", "nth"].includes(method)) {
    scopes.at(-2).push(...locatorSteps(method, node.arguments));
    return "frame";
  }
  if (receiver === "locator" && ["and", "or"].includes(method)) {
    const other = { scopes: [[]] };
    if (subject(node.arguments[0], page, context, other) !== "locator") return null;
    scopes[scopes.length - 1] = [null];
    // Frame compatibility matters for destination assertions. A mismatch
    // still leaves a recognizable locator for actions and reads.
    path.mismatch ||= other.mismatch || !mergeFramePaths(scopes, other.scopes);
    return "locator";
  }
  if (LOCATORS.has(method)) {
    scope.push(...locatorSteps(method, node.arguments));
    return "locator";
  }
  if (receiver === "frame" && method === "owner") {
    scopes.pop();
    return "locator";
  }
  if (receiver === "locator" && method === "describe") return "locator";
  return null;
}

function assertion(callee, page, context) {
  const object = member(callee.object);
  const expect = call(object?.property.name === "not" ? object.object : callee.object);
  if (!expect) return null;
  const kind = assertionKind(expect, page, context);
  if (!kind) return null;
  if (kind === "poll") return false;
  const path = { scopes: [[]] };
  const target = subject(expect.arguments[0], page, context, path);
  const matcher = callee.property.name;
  return (
    // A possible match only exempts the pending navigation. Earlier deadlines
    // and the separate interaction requirement remain decidable.
    (target === "page" || (target === "locator" && !path.mismatch)) &&
    (SHARED_MATCHERS.has(matcher) ||
      (target === "page" ? PAGE_MATCHERS.has(matcher) : LOCATOR_MATCHERS.has(matcher)))
  );
}

module.exports = { assertion, call, member, subject };
