import { fileParallelism } from './parallelism';
import { retry } from './retry';

export default {
  test: {
    projects: [{ test: { fileParallelism, retry } }],
  },
};
