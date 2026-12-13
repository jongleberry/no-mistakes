const options = { ...loadOptions(process.env.CI) };
const projects = [{ ...options, testDir: "desktop", testMatch: "**/*.pw.ts", testIgnore: [] }];
export default { projects };
