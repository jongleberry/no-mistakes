const setup = ["./a.js"];
export default () => {
  function add() { setup.push("./b.js"); } add();
  return { globalSetup: setup[1] };
};
