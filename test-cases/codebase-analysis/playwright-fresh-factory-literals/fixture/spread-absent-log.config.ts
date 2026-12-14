function buildConfig() {
  console.log("returning absent metadata");
  return {
    retries: 2,
  };
}

export default {
  projects: [{ name: "fresh", testDir: "fresh" }],
  ...buildConfig(),
};
