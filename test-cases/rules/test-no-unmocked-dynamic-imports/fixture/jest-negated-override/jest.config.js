const base = { testMatch: ["**/*.check.ts"] };
module.exports = mergeConfig(base, { testMatch: ["!**/slow/**"] });
