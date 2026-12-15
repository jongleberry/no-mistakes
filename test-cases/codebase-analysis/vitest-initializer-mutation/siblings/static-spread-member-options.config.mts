const groups = { unit: { name: "plain", include: ["backend/good.test.mts"] } };
export default { test: { projects: [{ test: { ...groups.unit } }] } };
