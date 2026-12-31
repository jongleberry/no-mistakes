module.exports = () => ({
  transform: { ".+": ["babel-jest", { configFile: "./factory/options.json" }] },
});
