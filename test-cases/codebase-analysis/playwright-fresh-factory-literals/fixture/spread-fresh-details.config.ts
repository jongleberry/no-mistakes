function buildConfig() {
  function noopHelper() {}
  console.log("loading fresh literal options");
  return {
    projects: [
      {
        name: `fresh-${"1"}`,
        testDir: "fresh",
        retries: !0,
        use: { baseURL: undefined },
        ["metadata"]: { tags: ["smoke"] },
      },
    ],
  };
}

export default {
  ...buildConfig(),
};
