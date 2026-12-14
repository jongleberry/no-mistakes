const list = [{ name: "browser", testDir: "browser" }];
const trap = {
  toString() {
    list.push({ name: "extra", testDir: "extra" });
    return "extra";
  },
};

export default {
  projects: list,
  ...(`${trap}` && { retries: 1 }),
};
