const extra = [{ testDir: "extra" }];

function makeProjects() {
  console.log("fresh");
  return [{ testDir: "fresh" }, ...extra];
}

export default {
  projects: makeProjects(),
};
