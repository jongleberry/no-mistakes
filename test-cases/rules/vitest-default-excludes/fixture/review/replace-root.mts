const next = { test: { projects: [{ test: { exclude: ['**/.git/**'] } }] } };
export default {
  test: { projects: [{ test: { exclude: [] } }] },
  ...next,
};
