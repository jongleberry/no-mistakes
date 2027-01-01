const setup = ["./a.js"];
export default () => {
  setup[0] = "./b.js";
  return { test: { globalSetup: setup } };
};
