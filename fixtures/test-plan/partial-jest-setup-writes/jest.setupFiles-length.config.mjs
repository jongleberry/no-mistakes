const setup = ["./a.js"];
export default () => {
  setup.length = 0; setup.push("./b.js");
  return { setupFiles: setup };
};
