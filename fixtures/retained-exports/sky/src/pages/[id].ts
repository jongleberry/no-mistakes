export const getStaticPaths = () => [{ params: { id: "a" } }];
export const ALL = () => new Response("ok");
export const prerender = true;
export const helper = () => 1;
