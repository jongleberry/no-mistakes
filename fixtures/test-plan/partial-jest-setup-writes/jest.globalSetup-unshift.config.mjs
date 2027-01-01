const setup = ["./a.js"];
export default () => {
  setup.unshift("./b.js");
  return { globalSetup: setup[0] };
};
