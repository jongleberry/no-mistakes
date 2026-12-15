export const project = {
  get inject() {
    return true;
  },
  test: { name: "plain", include: ["backend/good.test.mts"] },
};
