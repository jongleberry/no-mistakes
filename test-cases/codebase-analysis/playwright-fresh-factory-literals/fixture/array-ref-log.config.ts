function buildProjects() {
  const projects = [{ name: "fresh", testDir: "fresh" }];
  console.log(projects);
  return projects;
}

export default {
  projects: buildProjects(),
};
