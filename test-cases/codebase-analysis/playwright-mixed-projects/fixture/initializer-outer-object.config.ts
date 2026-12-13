const projects = [{ testDir: "browser" }];
const preset = {
  get retries() {
    projects.push({ testDir: "desktop" });
    return 1;
  },
};

const defaults = { preset };
function makeProjects() {
  const preset = { retries: 2 };
  const options = { ...defaults.preset };
  return projects;
}

export default { projects: makeProjects() };
