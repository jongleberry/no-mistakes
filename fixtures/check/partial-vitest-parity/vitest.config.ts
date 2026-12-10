import { project } from './project';

export default {
  test: { fileParallelism: process.env.PARALLEL === 'true', maxWorkers: 1, projects: [project] },
};
