const { defineConfig, mergeConfig } = require("vitest/config");

module.exports = mergeConfig(defineConfig({ test: { retry: 0 } }), { test: { globals: true } });
