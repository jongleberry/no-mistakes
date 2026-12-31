import { test as base, mergeTests } from "@playwright/test";
import { test as importedBase } from "./pw-reexport";

export const extended = base.extend({});
export const importedExtended = importedBase.extend({});
export const merged = mergeTests(extended, importedExtended);
export { test as reexportedTest } from "@playwright/test";
export { test as localTest } from "./pw-reexport";
export * from "./pw-shared";
