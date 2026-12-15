declare function buildTest(name: string): Record<string, unknown>;
const base = { test: { include: ["unit/**/*.test.mts"], setupFiles: ["./setup.mts"] } };
export default { test: { projects: [{ ...base, test: buildTest("other") }] } };
