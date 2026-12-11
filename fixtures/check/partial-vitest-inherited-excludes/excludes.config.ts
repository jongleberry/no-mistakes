import { exclusions } from './exclusions';

const settings = JSON.parse(process.env.FILTER_TEST_SETTINGS ?? '{}');

export default {
  test: { exclude: exclusions, projects: [{ extends: true, test: settings }] },
};
