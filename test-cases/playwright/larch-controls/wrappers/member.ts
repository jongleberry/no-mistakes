const plugin = loadPlugin();
export default plugin.wrap({ redirects: async () => [{ source: '/old', destination: '/home', permanent: false }] });
