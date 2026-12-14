const list = [{ name: "browser", testDir: "browser" }];
const trap = {
  toString() {
    list.push({ name: "extra", testDir: "extra" });
    return "extra";
  },
};

function makeProjects() {
  const label = `report-${trap}`;
  return list;
}

export default {
  projects: makeProjects(),
};
