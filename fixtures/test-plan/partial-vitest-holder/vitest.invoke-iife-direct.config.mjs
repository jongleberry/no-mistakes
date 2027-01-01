const config = { test: { include: ["known/**/*.test.js"] } };
export default () => {
  (() => { config.test.include.push("added/**/*.test.js"); })();
  return config;
};
