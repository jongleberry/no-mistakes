const config = { test: { include: ["known/**/*.test.js"] } };
export default () => {
  eval('config.test.include.push("added/**/*.test.js");');
  return config;
};
