export default {
  async rewrites() {
    return [{ source: '/other', destination: '/trees/42' }];
  },
};
