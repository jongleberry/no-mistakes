import { redirectPredeclaredLoop } from './validators.mts';

const projects = [{ name: 'chromium', testDir: './legacy' }];
redirectPredeclaredLoop(projects);

export default { projects };
