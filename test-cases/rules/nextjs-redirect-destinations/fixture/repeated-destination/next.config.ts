const nextConfig = {
  async redirects() {
    return [
      { source: "/team", destination: "/missing", permanent: true },
      { source: "/staff", destination: "/missing", permanent: true },
      { source: "/company", destination: "/about", permanent: true },
      { source: "/info", destination: "/about", permanent: true },
    ];
  },
};

export default nextConfig;
