function buildProjects() {
  const projects = [{ name: "fresh", testDir: "fresh" }];
  projects.push({ name: "extra", testDir: "fresh" });
  return projects;
}

export default {
  projects: buildProjects(),
};
