function buildConfig() {
  const projects = [{ name: "fresh", testDir: "fresh" }];
  projects.push({ name: "extra", testDir: "fresh" });
  return { projects };
}

export default {
  ...buildConfig(),
};
