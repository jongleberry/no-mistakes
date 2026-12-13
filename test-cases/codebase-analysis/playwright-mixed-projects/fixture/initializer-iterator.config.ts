const projects = [{ testDir: "browser" }];
const defaults = {
  *[Symbol.iterator]() {
    projects.push({ testDir: "desktop" });
    yield 1;
  },
};

function makeProjects() {
  const options = [...defaults];
  return projects;
}

export default { projects: makeProjects() };
