const setup = ["./a.js"];
export default () => {
  setup.unshift("./b.js");
  return { test: { setupFiles: setup } };
};
