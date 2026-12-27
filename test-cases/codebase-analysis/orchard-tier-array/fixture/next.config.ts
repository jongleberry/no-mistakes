const configs = [{ next: { basePath: "/docs" }, spare: {} }];
export default configs[process.env.MODE].next;
