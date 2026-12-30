const config = { test: { include: ["known/**/*.test.js"] } };
function add() { const list = config.test.include; list.push("added/**/*.test.js"); }
export default () => {
  [1].forEach(add);
  return config;
};
