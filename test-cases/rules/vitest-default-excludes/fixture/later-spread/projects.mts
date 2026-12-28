const budget = { testTimeout: 5000, hookTimeout: 5000 };
export const projects = [
  { extends: true, test: { name: 'a', exclude: ['**/zz/**'], ...budget } },
];
