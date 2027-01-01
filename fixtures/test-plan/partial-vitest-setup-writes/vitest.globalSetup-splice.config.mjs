const setup = ["./a.js"];
export default () => {
  setup.splice(0, 1, "./b.js");
  return { test: { globalSetup: setup } };
};
