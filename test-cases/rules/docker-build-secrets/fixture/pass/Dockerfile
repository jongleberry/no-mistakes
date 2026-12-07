FROM node:22
ARG NODE_ENV=production
RUN --mount=type=secret,id=SENTRY_AUTH_TOKEN cat /run/secrets/SENTRY_AUTH_TOKEN
