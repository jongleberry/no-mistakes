export default () => {
  const config = { test: {} };
  config.test.globalSetup = ["./b.js"];
  return config;
};
