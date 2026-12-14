const list = [{ name: "browser", testDir: "browser" }];
const trap = {
  toString() {
    list.push({ name: "extra", testDir: "extra" });
    return "x";
  },
};

function makeProjects() {
  const eq = trap == "x";
  return list;
}

export default {
  projects: makeProjects(),
};
