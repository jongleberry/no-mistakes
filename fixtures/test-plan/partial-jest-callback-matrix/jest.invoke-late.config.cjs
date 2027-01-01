const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
let add;
add = () => { config.testMatch.push("<rootDir>/added/**/*.test.js"); };
module.exports = () => {
  add();
  return config;
};
