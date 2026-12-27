const wrap = (config, options) => config;
export default wrap({ redirects: async () => [{ source: '/old', destination: '/home', permanent: false }] });
