// no-mistakes-disable-file vitest-project-policy: dynamic root setting
import { project } from './project';

export default {
  test: { fileParallelism: process.env.PARALLEL === 'true', maxWorkers: 1, projects: [project] },
};
