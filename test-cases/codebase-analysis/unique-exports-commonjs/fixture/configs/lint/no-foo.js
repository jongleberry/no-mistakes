module.exports = {
  meta: { type: 'problem' },
  create(context) {
    return { Identifier: (node) => context.report(node) };
  },
};
