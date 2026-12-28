import page from "./index.html"
export const server=Bun.serve({port:0,hostname:"127.0.0.1",routes:{"/page":page,"/ok":()=>new Response("OK")}})
