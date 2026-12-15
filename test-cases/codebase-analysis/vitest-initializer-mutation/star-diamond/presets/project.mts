export const project = {
  inject() {
    return true;
  },
  test: { name: "plain", include: ["backend/good.test.mts"] },
};
export { project as alias };
