import wrap from 'unknown-plugin';
export default wrap({
  async rewrites() {
    return [{ source: '/old', destination: '/orchard' }];
  },
});
