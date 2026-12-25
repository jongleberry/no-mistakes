const config = { testEnvironment: "node" };
if (process.env.CI) {
  config.testMatch = ["**/*.check.ts"];
}
module.exports = config;
