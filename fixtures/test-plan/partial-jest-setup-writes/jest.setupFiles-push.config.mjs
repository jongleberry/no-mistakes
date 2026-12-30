const setup = ["./a.js"];
export default () => {
  setup.push("./b.js");
  return { setupFiles: setup };
};
