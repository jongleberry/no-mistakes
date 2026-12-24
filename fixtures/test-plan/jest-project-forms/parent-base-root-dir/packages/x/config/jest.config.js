// `sub/a` is under the parent's `rootDir` only, as when Jest is started in `packages/x`.
module.exports = {
  rootDir: "..",
  projects: [
    { displayName: "a", rootDir: "sub/a" },
    { displayName: "b", rootDir: "sub/b" },
  ],
};
