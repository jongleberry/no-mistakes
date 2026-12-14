const list = [{ name: "browser", testDir: "browser" }];
const proxy = {};

function makeProjects() {
  const has = "k" in proxy;
  return list;
}

export default {
  projects: makeProjects(),
};
