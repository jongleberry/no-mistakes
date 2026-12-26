export default {
  async redirects() {
    return [{ source: '/', destination: '/api/login', permanent: false }];
  },
};
