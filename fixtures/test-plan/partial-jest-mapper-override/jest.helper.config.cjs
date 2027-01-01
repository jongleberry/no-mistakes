function base() {
  return { "^alias$": "<rootDir>/src/old.js" };
}
module.exports = {
  moduleNameMapper: {
    ...base(),
    "^alias$": "<rootDir>/src/new.js",
  },
};
