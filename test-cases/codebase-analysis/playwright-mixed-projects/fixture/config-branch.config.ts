function makeConfig() {
  if (process.env.CI) return { projects: [{ testDir: "desktop" }] };
  return { projects: [{ testDir: "browser" }] };
}

export default { ...makeConfig() };
