// No folder is named `packages/a` under any base, so this project cannot be resolved.
module.exports = {
  rootDir: "..",
  projects: [
    { displayName: "a", rootDir: "packages/a" },
    { displayName: "b", rootDir: "packages/b" },
  ],
};
