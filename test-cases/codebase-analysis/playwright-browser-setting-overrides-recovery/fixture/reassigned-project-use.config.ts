let options = { testIdAttribute: "data-old" };
options = { testIdAttribute: "data-new" };
export default {
  projects: [{ name: "reassigned-use", testDir: "e2e", use: { ...options } }],
};
