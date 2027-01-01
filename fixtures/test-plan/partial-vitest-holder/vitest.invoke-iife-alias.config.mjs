const config = { test: { include: ["known/**/*.test.js"] } };
export default () => {
  (() => { const list = config.test.include; list.push("added/**/*.test.js"); })();
  return config;
};
