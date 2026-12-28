const globs = ['**/node_modules/**', '**/.git/**'];
additionalIgnores.push(...globs);
new Matcher(...globs);
const unsafeGlobs = ['**/node_modules/**', '**/.git/**'];
modify(unsafeGlobs);
export default {
  test: {
    exclude: [...globs],
    projects: [{ test: { exclude: [...unsafeGlobs] } }],
  },
};
