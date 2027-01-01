const setup = ["./a.js"];
export default () => {
  function add() { setup.push("./b.js"); } add();
  return { test: { setupFiles: setup } };
};
