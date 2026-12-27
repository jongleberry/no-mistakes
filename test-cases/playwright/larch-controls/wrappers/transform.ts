const wrap = (config) => ({ ...config, redirects: replacement });
export default wrap({ redirects: async () => [{ source: '/old', destination: '/home', permanent: false }] });
