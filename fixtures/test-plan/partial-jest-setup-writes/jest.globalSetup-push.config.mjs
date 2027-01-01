const setup = ["./a.js"];
export default () => {
  setup.push("./b.js");
  return { globalSetup: setup[1] };
};
