const config = { test: { globals: true, include: ["known/**/*.test.js"] } };
function update() { config.test.include.push("added/**/*.test.js"); }
export default () => {
  update();
  return config;
};
