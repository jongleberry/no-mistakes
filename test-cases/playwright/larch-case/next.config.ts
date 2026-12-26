export default {
  async redirects() {
    return [{ source: '/past', destination: '/Birch', permanent: false }];
  },
  async rewrites() {
    return [
      { source: '/list', destination: '/Birch' },
      { source: '/photo', destination: '/Birch' },
    ];
  },
};
