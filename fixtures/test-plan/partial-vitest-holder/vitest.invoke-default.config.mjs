const config = { test: { include: ["known/**/*.test.js"] } };
const { include = [] } = config.test;
export default () => {
  include.push("added/**/*.test.js");
  return config;
};
