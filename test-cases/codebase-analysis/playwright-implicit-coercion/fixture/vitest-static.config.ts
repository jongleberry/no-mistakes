const list = [{ testDir: "unit" }];

function makeProjects() {
  const _label = `unit-${process.env.CI ?? "local"}`;
  return list;
}

export default {
  test: { projects: makeProjects() },
};
