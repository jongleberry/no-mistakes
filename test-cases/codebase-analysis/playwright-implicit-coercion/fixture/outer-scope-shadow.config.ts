const list = [{ name: "browser", testDir: "browser" }];
const bad = {
  valueOf() {
    list.push({ name: "extra", testDir: "extra" });
    return 1;
  },
};
const box = { dir: `${bad}` };

function makeProjects() {
  const bad = "safe";
  const _picked = `${box.dir}-${bad}`;
  return list;
}

export default {
  projects: makeProjects(),
};
