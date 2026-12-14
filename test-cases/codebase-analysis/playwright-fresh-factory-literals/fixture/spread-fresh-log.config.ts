function buildConfig() {
  console.log("preparing spread factory config");
  return {
    projects: [{ name: "fresh", testDir: "fresh" }],
  };
}

export default {
  ...buildConfig(),
};
