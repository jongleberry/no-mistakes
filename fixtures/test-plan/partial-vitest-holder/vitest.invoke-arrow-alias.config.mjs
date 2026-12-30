const config = { test: { include: ["known/**/*.test.js"] } };
const add = () => { const list = config.test.include; list.push("added/**/*.test.js"); };
export default () => {
  add();
  return config;
};
