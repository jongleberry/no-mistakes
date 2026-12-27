const wrap = loadPlugin();
export default wrap({ redirects: async () => [{ source: '/old', destination: '/home', permanent: false }] });
