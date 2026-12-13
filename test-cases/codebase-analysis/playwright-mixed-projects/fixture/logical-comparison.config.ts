export default {
  projects: [{ testDir: "browser" }],
  ...(!disabled && process.env.CI === "yes" && { workers: 1 }),
};
