const list = [{ testDir: "unit" }];
const trap = {
  toString() {
    list.push({ testDir: "extra" });
    return "extra";
  },
};

function makeProjects() {
  const _label = `unit-${trap}`;
  return list;
}

export default {
  test: { projects: makeProjects() },
};
