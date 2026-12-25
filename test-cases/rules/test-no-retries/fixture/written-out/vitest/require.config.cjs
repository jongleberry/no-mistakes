const { defineConfig, mergeConfig } = require("vitest/config");

module.exports = mergeConfig(defineConfig({ test: { retry: 2 } }), { test: { globals: true } });
