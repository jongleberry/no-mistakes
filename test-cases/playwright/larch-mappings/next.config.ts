export default {
  reactStrictMode: true,
  async redirects() {
    return [{ source: '/past', destination: '/trees/42', permanent: false }];
  },
  async rewrites() {
    return [
      { source: '/grove', destination: '/trees/42' },
      { source: '/notes/5', destination: '/trees/42' },
      { source: '/list', destination: '/trees/42' },
      { source: '/help', destination: '/trees/42' },
      { source: '/archive', destination: '/notes/help' },
      { source: '/manual', destination: '/notes/manual' },
    ];
  },
};
