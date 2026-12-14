declare function withDefaults(config: Record<string, unknown>): Record<string, unknown>;

export default withDefaults({
  projects: [{ name: "browser" }],
  ...(process.env.CI ? { testDir: "browser", use: { baseURL: "http://127.0.0.1:3000" } } : { name: "local" }),
});
