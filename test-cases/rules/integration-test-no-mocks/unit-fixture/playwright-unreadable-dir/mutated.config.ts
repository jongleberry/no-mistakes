const config = {
  projects: [{ name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /never/ }],
};
config.projects = createProjects();
export default config;
