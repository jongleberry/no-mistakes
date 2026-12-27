const wrap = (config) => config;
export default wrap({
  async rewrites() {
    return [{ source: '/old', destination: '/orchard' }];
  },
});
