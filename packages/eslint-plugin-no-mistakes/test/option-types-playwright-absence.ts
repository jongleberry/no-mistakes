import type { PlaywrightNoAbsenceOnlyAssertionsOptions } from "../src/index.js";
import type pluginRequire = require("../src/index.js");

export const absenceOnlyOptions: PlaywrightNoAbsenceOnlyAssertionsOptions = {
  registrationPackages: ["./fixtures"],
  positiveAssertionHelpers: ["assertMenuOpen"],
};
export const defaultAbsenceOnlyOptions: pluginRequire.PlaywrightNoAbsenceOnlyAssertionsOptions = {};
export const invalidAbsenceOnlyOptions: PlaywrightNoAbsenceOnlyAssertionsOptions = {
  // @ts-expect-error Positive assertion helpers must be strings.
  positiveAssertionHelpers: [1],
};

export const fixtureNavigation: pluginRequire.PlaywrightAssertAfterNavigationOptions = {
  registrationPackages: ["./fixture"],
};
export const fixtureLocators: pluginRequire.PlaywrightNoVoidedLocatorOptions = fixtureNavigation;
export const fixtureActions: pluginRequire.PlaywrightRequireInteractionOptions = {
  ...fixtureNavigation,
  allowTags: ["@preview"],
};
