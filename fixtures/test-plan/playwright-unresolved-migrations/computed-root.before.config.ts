const extra = process.env.EXTRA_KEY || "workers";

export default {
  projects: [{ name: "browser", testDir: "browser" }],
  [extra]: 1,
};
