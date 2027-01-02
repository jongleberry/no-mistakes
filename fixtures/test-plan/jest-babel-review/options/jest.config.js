const options = { configFile: "./custom.json" };
module.exports = { transform: { ".+": ["babel-jest", { ...options }] } };
