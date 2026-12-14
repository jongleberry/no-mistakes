const list = [{ name: "browser", testDir: "browser" }];

function makeProjects() {
  const _count = `${[list.push({ name: "extra", testDir: "extra" })].length}`;
  return list;
}

export default {
  projects: makeProjects(),
};
