module.exports = {
  projects: [
    { roots: getRoots(), moduleNameMapper: makeMapper() },
    { roots: [...folders], moduleNameMapper: { ...aliases } },
    { roots: [getFolder()], moduleNameMapper: { [pattern]: "./new.js" } },
    { moduleNameMapper: { "^theme$": getTarget() } },
  ],
};
