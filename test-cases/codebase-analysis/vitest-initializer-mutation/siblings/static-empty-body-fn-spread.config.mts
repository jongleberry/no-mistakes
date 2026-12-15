function makeRoot() {
  return {
    test: {
      projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }],
    },
  };
}
export default { ...makeRoot() };
