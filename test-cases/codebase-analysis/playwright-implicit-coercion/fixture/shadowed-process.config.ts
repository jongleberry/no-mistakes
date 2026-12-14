const list = [{ name: "browser", testDir: "browser" }];
const process = {
  get env() {
    list.push({ name: "extra", testDir: "extra" });
    return { CI: "1" };
  },
};

export default {
  projects: list,
  ...(process.env.CI && { retries: 1 }),
};
