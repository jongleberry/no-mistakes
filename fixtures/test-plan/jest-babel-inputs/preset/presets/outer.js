module.exports = () => ({
  plugins: ["./plugin"],
  presets: ["./inner/base"],
  env: { test: { plugins: ["./environment"] } },
  overrides: [{ plugins: ["./override"] }],
});
