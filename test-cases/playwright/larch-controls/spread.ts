const options = JSON.parse(process.env.LARCH_CONFIG || '{}');
export default {
  async rewrites() {
    return [{ source: '/grove', destination: '/trees/42' }];
  },
  ...options,
};
