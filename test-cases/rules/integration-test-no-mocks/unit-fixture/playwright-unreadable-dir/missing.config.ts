export default {
  projects: [
    { name: 'desktop', testDir: process.env.E2E_DIR, testMatch: /never/ },
    ...makeProjects(1),
  ],
};
