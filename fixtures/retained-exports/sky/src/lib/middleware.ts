export const onRequest = () => new Response("done");
export const ALL = () => new Response("ok");
export const prerender = true;
export const getStaticPaths = () => [{ params: { id: "a" } }];
