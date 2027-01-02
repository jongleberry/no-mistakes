const load = () => ({ babelrcRoots: true, rootMode: "upward", root: "./dynamic", cwd: ".", configFile: true });
module.exports = {
  transform: {
    ".+": ["babel-jest", {
      babelrcRoots: [], rootMode: "root", cwd: "./old", root: "./root",
      configFile: "./explicit.json", ...load(),
    }],
  },
};
