export default {
  async redirects() {
    return [
      { source: '/away', destination: 'https://example.org/news', permanent: false },
      { source: '/old', destination: '/middle', permanent: false },
      { source: '/middle', destination: '/orchard', permanent: false },
      { source: '/loop', destination: '/back', permanent: false },
      { source: '/back', destination: '/loop', permanent: false },
    ];
  },
  async rewrites() {
    return [
      {
        source: '/preview',
        destination: '/orchard',
        has: [{ type: 'query', key: 'preview' }],
        missing: [{ type: 'header', key: 'x-skip' }],
      },
    ];
  },
};
