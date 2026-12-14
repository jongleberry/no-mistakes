const list = [{ name: "browser", testDir: "browser" }];
const trap = {
  valueOf() {
    list.push({ name: "extra", testDir: "extra" });
    return 1;
  },
};

function makeProjects() {
  const less = trap < 2;
  return list;
}

export default {
  projects: makeProjects(),
};
