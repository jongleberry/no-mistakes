export default {
  reactStrictMode: true,
  compress: true,
  images: { formats: ['image/webp'] },
  async redirects() {
    return [
      { source: '/blog/:slug', destination: '/news/:slug', permanent: false },
      { source: '/PaSt', destination: '/trees/42', permanent: false },
    ];
  },
  async rewrites() {
    return [
      { source: '/Grove', destination: '/trees/42' },
      { source: '/notes/5', destination: '/trees/42' },
      { source: '/List', destination: '/trees/42' },
      { source: '/help', destination: '/trees/42' },
      { source: '/archive', destination: '/notes/help' },
      { source: '/manual', destination: '/notes/manual' },
    ];
  },
};
