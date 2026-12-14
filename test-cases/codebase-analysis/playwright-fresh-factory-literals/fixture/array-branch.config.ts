function buildProjects() {
  if (process.env.CI) {
    return [{ name: "ci", testDir: "fresh" }];
  }
  return [{ name: "fresh", testDir: "fresh" }];
}

export default {
  projects: buildProjects(),
};
