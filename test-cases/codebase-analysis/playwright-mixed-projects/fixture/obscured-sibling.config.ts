export default {
  projects: [
    { testDir: "desktop" },
    { testDir: getDirectory(), ...getOptions() },
    { testDir: getDirectory(), [key]: "browser" },
  ],
};
