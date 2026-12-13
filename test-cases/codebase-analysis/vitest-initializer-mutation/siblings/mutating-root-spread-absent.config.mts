declare function mutateExternally(): number;
function makeExtra() {
  const count = mutateExternally();
  return {};
}
export default {
  test: { projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }] },
  ...makeExtra(),
};
