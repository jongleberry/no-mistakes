const config = { root: "known", test: { globals: true, include: ["known/**/*.test.js"] } };
export default () => {
  config.root = ".";
  return config;
};
