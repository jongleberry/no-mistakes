const config = { test: { include: ["known/**/*.test.js"] } };
class Helper { add() { config.test.include.push("added/**/*.test.js"); } }
export default () => {
  new Helper().add();
  return config;
};
