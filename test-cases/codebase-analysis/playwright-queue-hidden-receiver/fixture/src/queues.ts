export interface QueueLike<T> {
  add(name: string, data: T): Promise<void>;
}

export const emailsQueue: QueueLike<{ userId: string }> = {
  async add(_name: string, _data: { userId: string }) {},
};
