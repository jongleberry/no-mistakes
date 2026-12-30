const setup = ["./a.js"];
export default () => {
  const alias = setup; alias.push("./b.js");
  return { test: { setupFiles: setup } };
};
