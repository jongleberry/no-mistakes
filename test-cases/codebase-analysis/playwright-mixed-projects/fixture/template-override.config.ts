export default {
  ...{ retries: 1 },
  projects: [{ ...{ [`testDir`]: process.env.TEST_DIR }, testDir: "desktop" }],
};
