declare function dispatch(req: unknown, res: unknown, next: unknown): void;
module.exports = (req, res, next) => dispatch(req, res, next);
