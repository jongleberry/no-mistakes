// `.` exists under every base: it is read from the parent's `rootDir`, not from `config/`.
module.exports = {
  rootDir: "..",
  projects: [{ displayName: "all", rootDir: "." }],
};
