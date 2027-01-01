const config = { test: { include: ["known/**/*.test.js"] } };
const [list] = [config.test.include];
export default () => {
  list.push("added/**/*.test.js");
  return config;
};
