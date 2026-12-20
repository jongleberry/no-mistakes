type Step = (page: number) => Promise<void>;

export async function run(step: Step) {
  for (let page = 0; page < 5; page++) {
    await step(page);
  }
}
