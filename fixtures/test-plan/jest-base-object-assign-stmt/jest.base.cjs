const config = {
  testMatch: ["<rootDir>/src/**/*.test.js"],
};
Object.assign(config, {
  setupFiles: ["<rootDir>/setup/env.js"],
});
module.exports = config;
