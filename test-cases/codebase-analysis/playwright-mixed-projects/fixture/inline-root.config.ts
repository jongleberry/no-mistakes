const directory = "desktop";
export default {
  ...{ projects: [{ ...{ retries: 2 }, testDir: directory, use: { ...{ testIdAttribute: "data-pw" } } }] },
};
