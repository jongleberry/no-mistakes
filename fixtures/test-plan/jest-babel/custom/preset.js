const defaults = () => ({ testEnvironment: "node" });
module.exports = {
  ...defaults(),
  transform: { ".+": ["babel-jest", { configFile: "./custom-babel.js" }] },
};
