const config = { test: { include: ["known/**/*.test.js"] } };
let add;
add = () => { config.test.include.push("added/**/*.test.js"); };
export default () => {
  add();
  return config;
};
