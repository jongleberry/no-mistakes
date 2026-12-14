function makeProjects() {
  return [{ name: "outer", testDir: "fresh" }];
}

function build() {
  function makeProjects() {
    return [{ name: "inner", testDir: "inner" }];
  }
  return makeProjects();
}

export default {
  projects: build(),
};
