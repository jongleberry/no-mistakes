const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
module.exports = () => {
  console.log(process.env.CI);
  return config;
};
