function makeProjects(name: string) {
  return [{ name, testDir: name }];
}

export default {
  projects: [{ name: "browser", testDir: "browser" }, ...makeProjects("desktop")],
};
