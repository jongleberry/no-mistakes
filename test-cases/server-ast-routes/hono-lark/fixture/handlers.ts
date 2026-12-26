export const guard = async (c, next) => next();
export default (c) => c.text("chirp");
