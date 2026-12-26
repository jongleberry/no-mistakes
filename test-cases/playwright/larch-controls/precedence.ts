export default {
  async rewrites() {
    return [{ source: '/fern/oak', destination: '/trees/6' }];
  },
  async redirects() {
    return [
      { source: '/fern/ash', destination: '/trees/1', permanent: true },
      { source: '/fern/:slug', destination: '/notes/:slug', permanent: false },
      { source: '/fern/elm', destination: '/trees/2', permanent: false },
      { source: '/ridge', destination: '/trees/3', permanent: true },
      { source: '/vale', destination: '/fern/elm', permanent: true },
    ];
  },
};
