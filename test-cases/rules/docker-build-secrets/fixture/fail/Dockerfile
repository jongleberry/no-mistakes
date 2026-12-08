FROM node:22
ARG SENTRY_AUTH_TOKEN
ENV API_KEY=hardcoded
RUN --mount=type=secret,id=SENTRY_AUTH_TOKEN echo ok
