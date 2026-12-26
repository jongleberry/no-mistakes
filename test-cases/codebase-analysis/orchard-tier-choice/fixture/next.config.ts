const configs = { live: { next: { basePath: "/docs" }, spare: {} } };
export default (process.env.MODE ? configs.live : {}).next;
