const config = (_mode: string) => ({ basePath: "/docs" });
export default process.env.LIVE ? config("live") : {};
