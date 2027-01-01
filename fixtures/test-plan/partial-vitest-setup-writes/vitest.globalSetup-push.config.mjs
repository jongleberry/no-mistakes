const setup = ["./a.js"];
export default () => {
  setup.push("./b.js");
  return { test: { globalSetup: setup } };
};
