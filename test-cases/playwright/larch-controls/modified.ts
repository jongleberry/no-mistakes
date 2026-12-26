const config = {
  async redirects() {
    return [{ source: '/old', destination: '/home', permanent: false }];
  },
  async rewrites() {
    return [{ source: '/alias', destination: '/home' }];
  },
};
config.redirects = loadRedirects();
export default config;
