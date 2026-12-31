const base = {};
Object.assign(base, { setupFiles: ["./setup/a.js"] });
module.exports = (o) => Object.assign({}, base, o);
