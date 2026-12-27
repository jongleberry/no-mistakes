export async function getWidget(): Promise<Widget | null> {
  return serverApi.get("/summary");
}

export async function getItem(id: string): Promise<Item> {
  return serverApi.get(`/api/v1/items/${id}`);
}

export async function listWidgets(): Promise<Widget[]> {
  return serverApi.get("/summary");
}

export async function getDynamic(path: string): Promise<Widget | null> {
  return retry(() => serverApi.get(path));
}

export async function getWrapped(): Promise<Widget | null> {
  return nullableEntity(serverApi.get("/summary"));
}
