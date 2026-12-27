const wrap = async (config) => config;
export default wrap({ redirects: async () => [{ source: '/old', destination: '/home', permanent: false }] });
