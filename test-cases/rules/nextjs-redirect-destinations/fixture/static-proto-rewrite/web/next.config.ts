export default {
  rewrites() {
    return {
      __proto__: {
        beforeFiles: [{ source: '/old', destination: '/missing-route' }],
      },
    };
  },
};
