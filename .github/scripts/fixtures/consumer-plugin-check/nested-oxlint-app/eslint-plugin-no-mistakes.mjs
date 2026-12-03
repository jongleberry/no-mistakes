export default {
  meta: { name: "no-mistakes" },
  rules: {
    "nested-rule": {
      create(context) {
        return {
          Program(node) {
            context.report({ node, message: "Nested plugin rule." });
          },
        };
      },
    },
  },
};
