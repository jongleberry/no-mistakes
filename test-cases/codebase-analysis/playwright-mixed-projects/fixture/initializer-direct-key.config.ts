const projects = [{ testDir: "browser" }];
const preset = {
  get retries() {
    projects.push({ testDir: "desktop" });
    return 1;
  },
};

const defaults = { preset };
function makeProjects() {
  const alias = defaults;
  const options = alias["preset"]["retries"];
  return projects;
}

export default { projects: makeProjects() };
