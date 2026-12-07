export class CrawlerTimeoutError extends Error {
  constructor(url: string) {
    super(`Timed out crawling ${url}`);
  }
}

export class HttpError extends Error {
  constructor(public readonly status: number) {
    super(`HTTP ${status}`);
  }
}

export class User {
  constructor(public readonly name: string) {}
}
