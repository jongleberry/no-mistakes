function makeProjects() {
  type Directory = string;
  interface Project { testDir: Directory }
  return [{ testDir: "desktop" }] satisfies Project[];
}
export default { projects: makeProjects() };
