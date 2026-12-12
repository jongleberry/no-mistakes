export default { ...(process.env.CI ? { projects: [] } : {}) };
