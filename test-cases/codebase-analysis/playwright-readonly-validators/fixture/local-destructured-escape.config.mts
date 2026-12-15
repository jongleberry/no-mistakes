const sink: { projects?: Array<{ testDir?: string }> } = {};
function save({ projects }: { projects: Array<{ testDir?: string }> }) {
  sink.projects = projects;
}

const config = { projects: [{ name: 'chromium', testDir: './tests' }] };
save(config);
sink.projects![0].testDir = './other';

export default config;
