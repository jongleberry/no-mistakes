const { mergeConfig } = require("vitest/config");

// Quiet: the rule reads vitest/require.config.cjs itself.
module.exports = mergeConfig(require("./require.config.cjs"), { test: { globals: true } });
