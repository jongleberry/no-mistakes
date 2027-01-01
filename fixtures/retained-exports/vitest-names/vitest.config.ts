const config = { test: { projects: process.env.CI ? ["./vite.unit.config.ts"] : [] } };
export default config;
