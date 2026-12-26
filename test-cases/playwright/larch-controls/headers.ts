export default {
  async headers() { return []; },
  async redirects() {
    return [{ source: '/old', destination: '/home', permanent: false }];
  },
  async rewrites() {
    return [{ source: '/alias', destination: '/home' }];
  },
};
