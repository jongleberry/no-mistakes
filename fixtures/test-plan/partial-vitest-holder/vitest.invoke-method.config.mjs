const config = { test: { include: ["known/**/*.test.js"] } };
const helper = { add() { config.test.include.push("added/**/*.test.js"); } };
export default () => {
  helper.add();
  return config;
};
