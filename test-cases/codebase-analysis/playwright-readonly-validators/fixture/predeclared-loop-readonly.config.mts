import { checkPredeclaredLoop } from './validators.mts';

const projects = [{ name: 'chromium', testDir: './tests' }];
checkPredeclaredLoop(projects);

export default { projects };
