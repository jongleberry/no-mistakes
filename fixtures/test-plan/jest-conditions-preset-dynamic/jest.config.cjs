function getPreset() {
  return "./preset.cjs";
}
module.exports = {
  preset: getPreset(),
  testMatch: ["**/*.test.js"],
};
