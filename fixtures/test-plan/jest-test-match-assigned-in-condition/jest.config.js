const config = { testEnvironment: "node" };

if (process.env.CI) {
  config.testMatch = ["**/*.check.js"];
}

module.exports = config;
