import { parallel } from './inherited';
import { settings } from './settings';

export default {
  test: { fileParallelism: parallel, projects: [{ extends: true, test: settings }] },
};
