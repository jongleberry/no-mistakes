function makeConfig(base = { projects: [{ testDir: "browser" }] }) {
  const extra = { retries: 2 };
  return { ...base, ...extra };
}
const base = makeConfig();
export default { ...base };
