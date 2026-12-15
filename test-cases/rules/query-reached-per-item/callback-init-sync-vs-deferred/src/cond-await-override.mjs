if (Math.random() > 0.5) {
  await Promise.resolve();
}

Promise.resolve = () => null;
