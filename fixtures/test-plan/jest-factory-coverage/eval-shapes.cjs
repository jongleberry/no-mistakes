const shared = { setupFiles: ["<rootDir>/setup/d.js"] };
module.exports = (opts, root = ".") => ({
  ...shared,
  ...Object.assign({}, opts),
  rootDir: root,
});
