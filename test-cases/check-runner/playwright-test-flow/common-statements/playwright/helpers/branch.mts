export async function checkInBranch(page: unknown, flag: boolean) {
  if (flag) {
    await unknownCheck(page);
  }
}

declare function unknownCheck(page: unknown): Promise<void>;
