const groups = {
  unit: {
    test: {
      projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }],
    },
  },
};
export default { ...groups.unit };
