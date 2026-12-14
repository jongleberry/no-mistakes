const addLegacy = require("./cjs-exclusion-factories.mjs").addLegacy;
const dropLegacy = require("./cjs-exclusion-factories.mjs").dropLegacy;

module.exports = {
  test: {
    projects: [
      { test: { name: "kept", include: ["kept/**/*.test.ts"] } },
      ...addLegacy(),
      ...dropLegacy(),
    ],
  },
};
