const plugins = ["./extra.js"];
const common = {
  extends: "./base.json",
  plugins: [...plugins, "./plugin.js"],
  env: { test: { plugins: ["./env.js"] } },
  overrides: [{ plugins: ["./override.js"] }],
};
module.exports = { ...common, ...require("./lib/common") };
