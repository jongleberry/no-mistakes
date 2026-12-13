function makeConfig() {
  const cfg = { projects: [{ testDir: "browser" }] };
  cfg.projects.push({ testDir: "desktop" });
  return cfg;
}

export default { ...makeConfig() };
