const config = { test: { globals: true, include: ["known/**/*.test.js"] } };
export default () => {
  config.test.include.push("added/**/*.test.js");
  return { ...config };
};
