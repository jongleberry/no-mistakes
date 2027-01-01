/** @example import("./ignored.js") */
export const first = 1;

/** A skipped comment spanning
 * two lines. */
/**
 * @example import("./ignored.js")
 * @type {import("./absent.js").Entry}
 */
export const missing = 1;
