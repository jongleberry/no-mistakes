const setup = ["./a.js"];
export default () => {
  setup.length = 0; setup.push("./b.js");
  return { globalSetup: setup[0] };
};
