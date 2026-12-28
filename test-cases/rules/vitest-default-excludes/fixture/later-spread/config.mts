import { timeouts, shared, partial } from './shared.mjs';

export default {
  test: {
    exclude: [],
    ...timeouts,
    projects: [
      { test: { exclude: [], ...shared } },
      { test: { ...partial }, ...timeouts },
      { test: { exclude: [] }, ...runtime() },
    ],
  },
};
