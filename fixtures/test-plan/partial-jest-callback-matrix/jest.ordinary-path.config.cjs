const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const path = require("node:path");
module.exports = () => {
  path.join("unit", "tests");
  return config;
};
