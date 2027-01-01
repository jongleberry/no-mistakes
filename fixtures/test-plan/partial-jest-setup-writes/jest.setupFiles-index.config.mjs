const setup = ["./a.js"];
export default () => {
  setup[0] = "./b.js";
  return { setupFiles: setup };
};
