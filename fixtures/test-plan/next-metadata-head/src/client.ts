export const serverApi = {
  head(url: string) {
    return fetch(url, { method: 'HEAD' });
  },
};
