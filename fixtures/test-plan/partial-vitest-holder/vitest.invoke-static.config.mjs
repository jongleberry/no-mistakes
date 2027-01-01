const config = { test: { include: ["known/**/*.test.js"] } };
class Helper { static add() { config.test.include.push("added/**/*.test.js"); } }
export default () => {
  Helper.add();
  return config;
};
