function makeProjects() {
  if (process.env.CI) return [{ testDir: "desktop" }];
  return [{ testDir: "browser" }];
}
export default { projects: makeProjects() };
