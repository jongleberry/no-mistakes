const defaults = {
  get retries() {
    throw new Error("outer getter");
  },
};

const makeConfig = function () {
  const defaults = { retries: 1 };
  const alias = defaults satisfies { retries: number };
  const config = { ...alias, projects: [{ testDir: "browser" }] };
  return config;
};

export default { ...makeConfig() };
