const make = () => ({
  test: {
    projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }],
  },
});
export default { ...make() };
