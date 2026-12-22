FROM busybox
RUN set -- apple && \
    [ "$1" = apple ] && \
    echo fruit
SHELL ["/bin/sh", "-c"]
RUN ["echo", "fruit"]
HEALTHCHECK CMD [ "$1" = apple ] || exit 1
ENTRYPOINT test -n "$1" && \
    [ "$1" = apple ]
CMD [ "$1" = apple ] && \
    echo fruit
ONBUILD RUN true && \
    [ "$1" = apple ]
