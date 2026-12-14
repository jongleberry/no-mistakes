const list = [{ name: "browser", testDir: "browser" }];
const hooks = {
  get label() {
    list.push({ name: "extra", testDir: "extra" });
    return "list";
  },
};

export default {
  projects: list,
  ...(process.env.CI && { reporter: hooks.label }),
};
