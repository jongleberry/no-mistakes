function helper() {}

function makeProjects() {
  helper();
  return [{ testDir: "fresh" }];
}

export default {
  projects: makeProjects(),
};
