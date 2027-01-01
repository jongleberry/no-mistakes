const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const preset = { verbose: true };
module.exports = () => {
  const options = { ...preset };
  return config;
};
