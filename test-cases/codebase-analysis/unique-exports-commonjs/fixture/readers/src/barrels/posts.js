module.exports = {
  viaSpread: (text) => text.toLowerCase(),
  viaAssign: (text) => text.toLowerCase(),
  viaBinding: (text) => text.toLowerCase(),
  viaReplaced: (text) => text.toLowerCase(),
  viaWrapped: (text) => text.toLowerCase(),
  viaGroup: (text) => text.toLowerCase(),
  viaThis: (text) => text.toLowerCase(),
  viaHolder: (text) => text.toLowerCase(),
  viaAssignedLocal: (text) => text.toLowerCase(),
  viaFilledLocal: (text) => text.toLowerCase(),
  onlySpread: (text) => text.toLowerCase(),
};
