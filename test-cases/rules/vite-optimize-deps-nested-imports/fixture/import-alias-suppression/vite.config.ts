export default {
  optimizeDeps: {
    include: [
      // no-mistakes-disable-next-line vite-optimize-deps-nested-imports
      "widgets > #broken",
      "widgets > #broken",
    ],
  },
};
