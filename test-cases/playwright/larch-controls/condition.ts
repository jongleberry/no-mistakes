export default {
  async redirects() {
    return [{ source: '/past', destination: '/trees/42', permanent: false,
      has: [{ type: 'header', key: 'x-larch' }] }];
  },
};
