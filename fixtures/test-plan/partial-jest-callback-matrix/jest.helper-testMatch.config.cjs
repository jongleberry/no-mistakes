const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
function update() { config.testMatch.push("<rootDir>/added/**/*.test.js"); }
module.exports = () => {
  update();
  return config;
};
