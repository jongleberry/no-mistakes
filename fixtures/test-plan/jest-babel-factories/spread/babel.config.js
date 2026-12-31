const common = {
  extends: "./base.json",
  plugins: ["./plugin.js"],
  presets: ["./preset.js"],
  env: { test: { plugins: ["./env.js"] } },
  overrides: [{ plugins: ["./override.js"] }],
};
module.exports = { ...common };
