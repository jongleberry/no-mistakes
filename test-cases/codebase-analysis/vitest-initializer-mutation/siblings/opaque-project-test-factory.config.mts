declare function loadEnv(): Record<string, string>;
declare function build(env: Record<string, string>): Record<string, unknown>;
function makeTest() {
  const env = loadEnv();
  return build(env);
}
export default { test: { projects: [{ test: makeTest() }] } };
