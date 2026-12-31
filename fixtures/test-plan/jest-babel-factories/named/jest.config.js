module.exports = { transform: { ".+": ["<rootDir>/wrapper.mjs", { configFile: "./custom.json" }] } };
