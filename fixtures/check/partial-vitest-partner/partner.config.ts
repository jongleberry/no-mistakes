import { fileParallelism } from './unknown';
import { maxWorkers } from './partner';

export default {
  test: {
    fileParallelism: true,
    maxWorkers: 2,
    projects: [{ test: { fileParallelism, maxWorkers } }],
  },
};
