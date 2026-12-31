module.exports = { transform: { ".+": ["<rootDir>/wrapper.js", { configFile: "./custom.json" }] } };
