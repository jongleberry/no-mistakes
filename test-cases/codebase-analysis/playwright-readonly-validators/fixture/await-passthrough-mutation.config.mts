import { asyncIdentity } from './validators.mts';

const config = { projects: [{ name: 'chromium', testDir: './tests' }] };
const same = await asyncIdentity(config);
same.projects = [];

export default config;
