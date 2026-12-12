"use strict";

const LOCATOR_CREATORS = new Set([
  "locator",
  "frameLocator",
  "getByAltText",
  "getByLabel",
  "getByPlaceholder",
  "getByRole",
  "getByTestId",
  "getByText",
  "getByTitle",
]);
const LOCATOR_CHAINS = new Set([
  "filter",
  "first",
  "last",
  "nth",
  "and",
  "or",
  "contentFrame",
  "owner",
  "describe",
]);

// Navigation follows page identity through chains, even on loosely typed receivers.
// Only describe requires a proven locator there.
function isNavigationLocator(method, kind) {
  return (
    LOCATOR_CREATORS.has(method) ||
    (LOCATOR_CHAINS.has(method) && (method !== "describe" || kind === "locator"))
  );
}

function isLocatorMethod(method, kind) {
  return (
    (kind === "page" || kind === "locator") &&
    (LOCATOR_CREATORS.has(method) || (kind === "locator" && LOCATOR_CHAINS.has(method)))
  );
}

const CAPPED_LOCATOR_MATCHERS = [
  "toBeAttached",
  "toBeChecked",
  "toBeDisabled",
  "toBeEditable",
  "toBeEmpty",
  "toBeEnabled",
  "toBeFocused",
  "toBeHidden",
  "toBeInViewport",
  "toBeVisible",
  "toContainText",
  "toHaveAttribute",
  "toHaveClass",
  "toHaveCount",
  "toHaveCSS",
  "toHaveId",
  "toHaveJSProperty",
  "toHaveRole",
  "toHaveText",
  "toHaveValue",
  "toHaveValues",
];
const LOCATOR_MATCHERS = new Set([
  ...CAPPED_LOCATOR_MATCHERS,
  "toContainClass",
  "toHaveAccessibleDescription",
  "toHaveAccessibleErrorMessage",
  "toHaveAccessibleName",
]);

module.exports = {
  CAPPED_LOCATOR_MATCHERS,
  LOCATOR_MATCHERS,
  isLocatorMethod,
  isNavigationLocator,
};
