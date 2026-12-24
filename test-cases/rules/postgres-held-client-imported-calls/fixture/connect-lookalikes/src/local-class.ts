class Pool {
  async connect() {
    return { release() {} };
  }
}

export async function localClass(target: Pool, url: string) {
  const connection = await target.connect();
  try {
    await fetch(url);
  } finally {
    connection.release();
  }
}
