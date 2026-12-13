function makeConfig() {
  const config = { projects: [{ testDir: "browser" }] };
  const previous = config.projects.length, count = config.projects.push({ testDir: "desktop" });
  return config;
}

export default { ...makeConfig() };
