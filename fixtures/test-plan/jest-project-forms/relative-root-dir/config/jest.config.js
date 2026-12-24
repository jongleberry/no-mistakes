// `config/packages/a` does not exist: the relative `rootDir`s are found from the plan root.
module.exports = {
  rootDir: "..",
  projects: [
    { displayName: "a", rootDir: "packages/a" },
    { displayName: "b", rootDir: "packages/b" },
  ],
};
