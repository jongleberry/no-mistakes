const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
module.exports = () => {
  const isCI = !!process.env.CI;
  return config;
};
