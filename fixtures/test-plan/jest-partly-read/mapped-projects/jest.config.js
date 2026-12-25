const config = { projects: [{ displayName: "unit", setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] }] };
config.projects = config.projects.map((project) => ({ ...project, clearMocks: true }));

module.exports = config;
