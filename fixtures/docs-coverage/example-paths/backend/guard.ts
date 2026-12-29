export class TopicSearchError extends Error {}

export function isTopicSearchError(error: unknown) {
  return error instanceof TopicSearchError;
}
