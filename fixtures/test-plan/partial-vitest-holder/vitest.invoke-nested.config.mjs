const config = { test: { include: ["known/**/*.test.js"] } };
const { settings: { include } } = { settings: config.test };
export default () => {
  include.push("added/**/*.test.js");
  return config;
};
