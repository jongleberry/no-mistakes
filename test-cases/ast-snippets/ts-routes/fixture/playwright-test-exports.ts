import { test as base, mergeTests } from "@playwright/test";
import * as pwNs from "@playwright/test";
import { test as importedBase } from "./pw-reexport";
import * as localNs from "./pw-ns";

export const extended = base.extend({});
export const importedExtended = importedBase.extend({});
export const aliasedImported = importedBase;
export const merged = mergeTests(extended, importedExtended);
export const pwNsTest = pwNs.test;
export const localNsTest = localNs.test.extend({});
export const nsVal = pwNs;
export const notTestProp = pwNs.expect;
export const originNotNs = base.test;
export const callNotId = (() => pwNs)().test;
export { test as reexportedTest } from "@playwright/test";
export { test as localTest } from "./pw-reexport";
export * from "@playwright/test";
export * from "./pw-shared";
