import { mutateDeepBox } from './validators.mts';

const config = { projects: [{ name: 'chromium', testDir: './tests' }] };
mutateDeepBox(config);

export default config;
