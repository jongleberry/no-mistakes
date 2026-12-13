const projects = [{ testDir: "browser" }];

function addProject() {
  projects.push({ testDir: "desktop" });
  return true;
}

export default {
  projects,
  ...(addProject() ? { workers: 1 } : {}),
};
