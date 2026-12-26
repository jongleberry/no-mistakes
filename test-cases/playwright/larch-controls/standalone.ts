const config = {
  output: 'standalone',
  async redirects() {
    return [{ source: '/old', destination: '/home', permanent: false }];
  },
  async rewrites() {
    return [{ source: '/alias', destination: '/home' }];
  },
};
export default config;
