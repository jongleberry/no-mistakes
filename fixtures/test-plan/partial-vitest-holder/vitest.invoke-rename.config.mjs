const config = { test: { include: ["known/**/*.test.js"] } };
const { include: list } = config.test;
export default () => {
  list.push("added/**/*.test.js");
  return config;
};
