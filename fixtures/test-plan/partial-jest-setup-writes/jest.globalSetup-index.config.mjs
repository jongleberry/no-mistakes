const setup = ["./a.js"];
export default () => {
  setup[0] = "./b.js";
  return { globalSetup: setup[0] };
};
