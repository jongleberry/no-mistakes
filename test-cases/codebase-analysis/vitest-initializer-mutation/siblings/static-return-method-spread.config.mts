function makeConfig() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const extras = {
    count: 1,
    helper() {},
    set other(_value: number) {},
  };
  return { ...extras, test: { projects } };
}
export default { ...makeConfig() };
