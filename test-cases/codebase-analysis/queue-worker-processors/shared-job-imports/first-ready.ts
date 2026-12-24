export function firstReady<T>(first: T, second: T) {
  return process.env.USE_SECOND ? second : first;
}
