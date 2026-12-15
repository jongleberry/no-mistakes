export const getterRootPreset = {
  get inject() {
    return true;
  },
  test: {
    projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }],
  },
};
