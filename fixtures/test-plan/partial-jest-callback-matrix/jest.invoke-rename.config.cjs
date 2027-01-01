const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const { testMatch: list } = config;
module.exports = () => {
  list.push("<rootDir>/added/**/*.test.js");
  return config;
};
