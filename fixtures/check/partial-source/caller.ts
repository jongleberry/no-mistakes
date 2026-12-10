import './barrel';

export function caller() {
  // no-mistakes-disable-next-line forbidden-calls: legacy timer migration
  setTimeout(() => {}, 1);
}
