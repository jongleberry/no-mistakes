const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
function add() { config.testMatch.push("<rootDir>/added/**/*.test.js"); }
module.exports = () => {
  [1].forEach(add);
  return config;
};
