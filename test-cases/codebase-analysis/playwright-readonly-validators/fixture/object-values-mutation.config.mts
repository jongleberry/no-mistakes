import { mutateObjectValues } from './validators.mts';

const config = { projects: [{ name: 'chromium', testDir: './tests' }] };
mutateObjectValues(config);

export default config;
