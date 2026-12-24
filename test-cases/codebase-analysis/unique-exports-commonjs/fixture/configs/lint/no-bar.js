module.exports = {
  meta: { type: 'suggestion' },
  create: (context) => ({ Program: (node) => context.report(node) }),
};
