import router from "./goods";
const wrap = (request, response, next) => router(request, response, next);
module.exports = wrap;
