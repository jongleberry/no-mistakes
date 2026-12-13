function makeRoot() {
  const config = { test: { include: ["backend/good.test.mts"] } };
  const count = config.test.include.push("backend/good.mock.test.mts");
  return config;
}
export default { ...makeRoot() };
