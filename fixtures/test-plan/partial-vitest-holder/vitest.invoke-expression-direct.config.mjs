const config = { test: { include: ["known/**/*.test.js"] } };
const add = function () { config.test.include.push("added/**/*.test.js"); };
export default () => {
  add();
  return config;
};
