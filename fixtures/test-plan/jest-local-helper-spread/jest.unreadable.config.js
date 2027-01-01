function shared(o) {
  if (process.env.CI) return { testMatch: ["<rootDir>/test/**/*.spec.js"] };
  return { testMatch: ["<rootDir>/src/*.test.js"] };
}
module.exports = { ...shared({ testMatch: ["**/none/*.js"] }) };
