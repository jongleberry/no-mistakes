// An inline project without `rootDir` gets this folder, not the `rootDir` below.
module.exports = {
  rootDir: "src",
  projects: [
    { displayName: "a", roots: ["<rootDir>/packages/a"] },
    { displayName: "b", roots: ["<rootDir>/packages/b"] },
  ],
};
