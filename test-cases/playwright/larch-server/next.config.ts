export default {
  output: 'standalone',
  async headers() {
    return [{ source: '/orchard', headers: [{ key: 'X-Orchard', value: 'pear' }] }];
  },
  async redirects() {
    return [{ source: '/old', destination: '/orchard', permanent: false }];
  },
  async rewrites() {
    return [
      { source: '/market', destination: '/orchard' },
      { source: '/local', destination: '/orchard' },
    ];
  },
};
