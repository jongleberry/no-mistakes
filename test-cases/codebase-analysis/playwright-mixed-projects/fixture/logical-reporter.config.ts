export default {
  projects: [{ testDir: "browser" }],
  ...(process.env.CI && { reporter: [["html", { open: "never" }], ["list"]] }),
};
