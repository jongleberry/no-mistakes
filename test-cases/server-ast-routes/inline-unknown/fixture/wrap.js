const router = globalThis.router || globalThis.selectRouter();
module.exports = (req, res, next) => router(req, res, next);
