const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
function add() { const list = config.testMatch; list.push("<rootDir>/added/**/*.test.js"); }
module.exports = () => {
  [1].forEach(add);
  return config;
};
