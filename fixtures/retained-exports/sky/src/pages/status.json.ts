export const GET = () => Response.json({ ready: true });
export const helper = 42;
export const getStaticPaths = () => [{ params: { id: "a" } }];
