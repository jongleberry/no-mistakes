const list = [{ name: "browser", testDir: "browser" }];
const hooks = {
  get mode() {
    list.push({ name: "extra", testDir: "extra" });
    return "ci";
  },
};

function makeProjects() {
  const mode = hooks.mode;
  return list;
}

export default {
  projects: makeProjects(),
};
