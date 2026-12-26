export default {
  basePath: '/garden',
  async rewrites() {
    return [{ source: '/grove', destination: '/trees/42' }];
  },
};
