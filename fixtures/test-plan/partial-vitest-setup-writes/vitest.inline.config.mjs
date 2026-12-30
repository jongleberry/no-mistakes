const setup = [];
export default () => {
  setup.push("./b.js");
  return { test: { projects: [{ test: { name: "one", setupFiles: setup } }] } };
};
