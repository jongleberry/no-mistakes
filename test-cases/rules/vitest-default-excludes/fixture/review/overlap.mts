import { replacement } from './helper.mjs';
export default {
  test: {
    exclude: ['**/.git/**'],
    ...replacement,
  },
};
