const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
function update(value) { value.testMatch.push("<rootDir>/added/**/*.test.js"); }
module.exports = () => {
  update(config);
  return config;
};
