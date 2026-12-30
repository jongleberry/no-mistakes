export default () => {
const list = ["known/**/*.test.js"];
list.push("added/**/*.check.js");
return { test: { globals: true, include: list } };
};
