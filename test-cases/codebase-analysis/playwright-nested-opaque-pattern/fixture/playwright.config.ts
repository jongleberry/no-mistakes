const overrides = { ...loadOptions(process.env.CI) };
const projects = [
  { name: "web", testMatch: "**/*.pw.ts", ...overrides, testDir: "desktop" },
];
export default { projects };
