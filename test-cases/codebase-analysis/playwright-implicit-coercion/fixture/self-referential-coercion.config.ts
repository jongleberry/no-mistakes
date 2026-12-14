const list = [{ name: "browser", testDir: "browser" }];
const cycle: { dir: any } = {
  dir: (1 + cycle.dir) === 1 ? "a" : "b",
};

function makeProjects() {
  const _a = `${cycle.dir}`;
  return list;
}

export default {
  projects: makeProjects(),
};
