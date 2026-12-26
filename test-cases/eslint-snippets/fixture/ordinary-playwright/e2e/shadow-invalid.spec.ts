async function pine(locator, ready) {
  try {
    const flag = await locator.isVisible();
    if (ready) {
      let flag = ready;
      flag = !ready;
      record(flag);
    }
    return flag;
  } catch {
    return false;
  }
}
