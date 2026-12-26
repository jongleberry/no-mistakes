const console = {
  log() {
    throw new Error("stop");
  },
};

export async function shadowLog(page) {
  console.log("opening");
  await page.goto("/uncertain");
}

export async function resetPage(page) {
  var page = null;
  await page.goto("/uncertain");
}

export class ChangingPage {
  constructor(page) {
    this.page = page;
  }
  async arrive() {
    await this.page.goto("/stored", { timeout: ((this.page = null), 1000) });
    await this.page.goto("/uncertain");
  }
}
