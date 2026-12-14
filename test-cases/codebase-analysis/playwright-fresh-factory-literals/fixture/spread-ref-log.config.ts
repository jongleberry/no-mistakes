function buildConfig() {
  const projects = [{ name: "fresh", testDir: "fresh" }];
  console.log(projects);
  return { projects };
}

export default {
  ...buildConfig(),
};
