ARG REG=ghcr.io/acme
ARG DIGEST=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
ARG UNSET_TAG

FROM --platform=$BUILDPLATFORM ${REG}/node:22@sha256:${DIGEST} AS builder
COPY --from=gcr.io/distroless/static@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef /etc/ssl /etc/ssl
COPY --from=alpine:3.20 /bin/busybox /bin/busybox

FROM builder AS intermediate
RUN echo intermediate

FROM ghcr.io/acme/runtime:22
RUN echo unpinned

FROM ghcr.io/acme/node:${UNSET_TAG}
RUN echo unresolved

FROM scratch AS final
COPY --from=builder /app /app
COPY --from=0 /out /out
# no-mistakes-disable-next-line container-image-policy: approved exception
COPY --from=ubuntu:24.04 /bin/true /bin/true
