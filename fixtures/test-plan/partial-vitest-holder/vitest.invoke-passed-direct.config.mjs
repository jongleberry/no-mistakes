const config = { test: { include: ["known/**/*.test.js"] } };
function add() { config.test.include.push("added/**/*.test.js"); }
export default () => {
  [1].forEach(add);
  return config;
};
