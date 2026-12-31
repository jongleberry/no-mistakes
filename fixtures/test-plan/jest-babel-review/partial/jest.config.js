const load = () => ({});
module.exports = { transform: { ".+": ["babel-jest", { configFile: "./partial.json", ...load() }] } };
