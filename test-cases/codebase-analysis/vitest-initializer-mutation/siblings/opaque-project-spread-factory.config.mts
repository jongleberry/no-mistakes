declare function loadEnv(): Record<string, string>;
declare function build(env: Record<string, string>): Record<string, unknown>;
function makeProject() {
  const env = loadEnv();
  return build(env);
}
export default { test: { projects: [{ ...makeProject() }] } };
