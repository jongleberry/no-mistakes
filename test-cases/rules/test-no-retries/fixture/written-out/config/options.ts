const createOptions = () => ({ retries: 2 });

function createLegacyOptions() {
  return { retries: 3 };
}

export { createOptions, createLegacyOptions as createOld };
