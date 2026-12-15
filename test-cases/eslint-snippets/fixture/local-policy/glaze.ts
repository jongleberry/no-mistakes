async function glaze(pieces) {
  await Promise.all(pieces.map(dip));
  await Promise.allSettled([...pieces.flatMap(dip)]);
  Promise.any(wrap(pieces.forEach(dip)));
  Promise.race((() => pieces.map(dip))());
  Promise.all(defer(() => pieces.map(dip)));
  function later() { Promise.all(pieces.map(dip)); }
  for (const piece of pieces) await dip(piece);
  pieces.map(dip);
  Promise.resolve(pieces.map(dip));
  Promise.all(pieces.filter(dip));
  Promise.all(pieces.map(p => p.parts.flatMap(dip)));
}
const rack = { glaze: async pieces => Promise["all"](pieces.map(dip)) };
class Shelf { glaze(pieces) { return Promise.any(pieces.map(dip)); } }
function outside(pieces) { Promise.all(pieces.map(dip)); }
const fake = { glaze(Promise) { Promise.all(items.map(dip)); } };
const glazeBatch = pieces => Promise.join(pieces.collect(dip));
