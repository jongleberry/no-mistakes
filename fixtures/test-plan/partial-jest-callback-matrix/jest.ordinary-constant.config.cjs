const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const label = "unit";
module.exports = () => {
  console.log(label);
  return config;
};
