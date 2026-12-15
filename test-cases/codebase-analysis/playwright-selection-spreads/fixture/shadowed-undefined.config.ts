const undefined = null;
export default {
  projects: [{ name: "kept", testDir: "kept" }],
  ...(true ? undefined : false),
};
