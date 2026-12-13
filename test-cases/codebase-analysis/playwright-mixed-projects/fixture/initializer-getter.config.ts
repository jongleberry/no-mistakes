const projects = [{ testDir: "browser" }];
const defaults = {
  get retries() {
    projects.push({ testDir: "desktop" });
    return 1;
  },
};

function makeProjects() {
  const options = { ...defaults };
  return projects;
}

export default { projects: makeProjects() };
