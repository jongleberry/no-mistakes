const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
module.exports = () => {
  loadEnv(mode, process.cwd());
  return config;
};
