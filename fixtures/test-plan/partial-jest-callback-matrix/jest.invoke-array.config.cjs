const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const [list] = [config.testMatch];
module.exports = () => {
  list.push("<rootDir>/added/**/*.test.js");
  return config;
};
