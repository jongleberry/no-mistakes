function buildConfig() {
  if (process.env.CI) {
    return { projects: [{ name: "ci", testDir: "fresh" }] };
  }
  return { projects: [{ name: "fresh", testDir: "fresh" }] };
}

export default {
  ...buildConfig(),
};
