/** @param {Array<import("./ledger.js").Credit>} entries */
exports.total = (entries) => entries.reduce((sum, entry) => sum + entry.units, 0);
