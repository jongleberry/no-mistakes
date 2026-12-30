const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
module.exports = () => {
  const plugins = []; plugins.push(react());
  return config;
};
