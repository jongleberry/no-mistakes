const makeUnit = () => ({ name: "plain", include: ["backend/good.test.mts"] });
export default { test: { projects: [{ test: { ...makeUnit() } }] } };
