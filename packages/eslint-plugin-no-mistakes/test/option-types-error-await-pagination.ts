import type {
  NoObjectAssignErrorOptions,
  NoSequentialIndependentAwaitsOptions,
  PaginationNoExactLimitHasNextOptions,
} from "../src/index.js";
import pluginRequire = require("../src/index.js");

export const errorAssignmentOptions: NoObjectAssignErrorOptions = {
  constructors: ["ServiceFailure"],
};
export const sequentialAwaitOptions: NoSequentialIndependentAwaitsOptions = { minRun: 4 };
export const exactLimitPaginationOptions: PaginationNoExactLimitHasNextOptions = {
  names: ["nextPage"],
};
export const commonJsPaginationOptions: pluginRequire.PaginationNoExactLimitHasNextOptions = {};

// @ts-expect-error The await run threshold takes a number.
export const invalidAwaitThreshold: NoSequentialIndependentAwaitsOptions = { minRun: "4" };
