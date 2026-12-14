declare function takeLock(id: number): void;
export const handlers = [1].map(id => {
  const reserve = () => takeLock(id); // lock-reason: prevents: duplicate claims; writer: retry
  // lock-reason: prevents: duplicate claims; writer: retry
  const retry = () => takeLock(id);
  const undocumented = () => takeLock(id);
  return [reserve, retry, undocumented];
});
// lock-reason: prevents: duplicate claims; writer: retry
export const reserve = (db: number) =>
  (id: number) => takeLock(id);
// lock-reason: prevents: duplicate claims; writer: retry
export const outside = [1].map(id => {
  const nested = () => takeLock(id);
  return nested;
});
[1].map(id => {
  function later() { takeLock(id) } /* lock-reason: prevents: duplicate claims; writer: retry */ takeLock(2);
  return later;
});
// lock-reason: prevents: duplicate claims; writer: retry
export const wrapped = ((db: number) =>
  ((id: number) => (takeLock(id))));
