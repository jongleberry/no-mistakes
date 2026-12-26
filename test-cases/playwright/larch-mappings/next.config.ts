export default {
  reactStrictMode: true,
  compress: true,
  images: { formats: ['image/webp'] },
  async redirects() {
    return [
      { source: '/blog/:slug', destination: '/news/:slug', permanent: false },
      { source: '/past', destination: '/trees/42', permanent: false },
    ];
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
