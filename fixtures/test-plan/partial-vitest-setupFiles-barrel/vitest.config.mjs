import { list } from './values.mjs';

export default {
  test: {
    projects: [
      { test: { name: 'one', include: ['known/**/*.test.js'], setupFiles: list } },
      { test: { name: 'two', include: ['added/**/*.test.js'] } },
    ],
  },
};
