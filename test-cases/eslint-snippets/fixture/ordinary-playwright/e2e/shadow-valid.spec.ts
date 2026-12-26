async function pine(locator, ready) {
  try {
    if (ready) {
      const flag = await locator.isVisible();
      record(flag);
    }
    const flag = ready;
    return flag;
  } catch {
    return false;
  }
}
