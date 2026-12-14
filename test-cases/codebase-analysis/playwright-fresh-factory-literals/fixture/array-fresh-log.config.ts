function buildProjects() {
  console.log("preparing array factory projects");
  return [{ name: "fresh", testDir: "fresh" }];
}

export default {
  projects: buildProjects(),
};
