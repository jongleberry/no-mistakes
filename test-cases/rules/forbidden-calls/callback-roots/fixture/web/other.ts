schedule(
  () => fetch("/wrong"),
  () => fetch("/second"),
);
schedule(...args);
schedule(null, missing);
