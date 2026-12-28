const base = { exclude: [] };
const copy = { ...base };
copy.exclude.push('**/.git/**', '**/node_modules/**');
export default {
  test: {
    projects: [
      { test: { exclude: [], ...base } },
      { test: { ...base } },
    ],
  },
};
