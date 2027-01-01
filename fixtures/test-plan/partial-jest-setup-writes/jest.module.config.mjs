const setup = ["./a.js"];
setup.push("./b.js");
export default () => {
  setup.push("./a.js");
  return { setupFiles: setup };
};
