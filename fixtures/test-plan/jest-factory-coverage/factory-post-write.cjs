const base = { testMatch: ["**/*.test.js"] };
base.setupFiles = ["./setup/a.js"];
module.exports = () => base;
