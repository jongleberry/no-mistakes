import { mutateViaCallbackArguments } from './validators.mts';

const config = { projects: [{ name: 'chromium', testDir: './tests' }] };
mutateViaCallbackArguments(config);

export default config;
