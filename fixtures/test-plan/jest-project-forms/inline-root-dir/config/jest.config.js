// `<rootDir>` in a project's `rootDir` is this folder, whatever `rootDir` says here.
module.exports = {
  rootDir: "..",
  projects: [
    { displayName: "a", rootDir: "<rootDir>/../packages/a" },
    { displayName: "b", rootDir: "<rootDir>/../packages/b" },
  ],
};
