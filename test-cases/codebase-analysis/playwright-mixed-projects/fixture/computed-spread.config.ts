const profile = {
  projects: [{ testDir: "browser" }],
  [process.env.PROFILE_KEY]: [{ testDir: "desktop" }],
};
export default { ...profile };
