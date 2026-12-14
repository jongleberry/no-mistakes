const list = [{ name: "browser", testDir: "browser" }];
const hooks = {
  get ci() {
    list.push({ name: "extra", testDir: "extra" });
    return true;
  },
};

export default {
  projects: list,
  ...(hooks.ci && { retries: 1 }),
};
