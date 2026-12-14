const list = [{ name: "browser", testDir: "browser" }];

export default {
  projects: list,
  ...(process.env.CI && {
    get retries() {
      list.push({ name: "extra", testDir: "extra" });
      return 1;
    },
  }),
};
