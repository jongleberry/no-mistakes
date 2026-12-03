#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <wctype.h>

#include "tree_sitter/parser.h"

#define MAX_HEREDOCS 10
#define DEL_SPACE 512

typedef struct {
    bool in_heredoc;
    bool stripping_heredoc;
    unsigned heredoc_count;
    char heredocs[MAX_HEREDOCS][DEL_SPACE];
} scanner_state;

enum TokenType {
    HEREDOC_MARKER,
    HEREDOC_LINE,
    HEREDOC_END,
    HEREDOC_NL,
    ERROR_SENTINEL,
};

void *tree_sitter_dockerfile_external_scanner_create() {
    return calloc(1, sizeof(scanner_state));
}

void tree_sitter_dockerfile_external_scanner_destroy(void *payload) {
    free(payload);
}

unsigned tree_sitter_dockerfile_external_scanner_serialize(void *payload,
                                                           char *buffer) {
    scanner_state *state = payload;
    if (!state)
        return 0;

    unsigned pos = 0;
    buffer[pos++] = state->in_heredoc;
    buffer[pos++] = state->stripping_heredoc;

    for (unsigned i = 0; i < state->heredoc_count; i++) {
        // Add the ending null byte to the length since we'll have to copy it as
        // well.
        unsigned len = strlen(state->heredocs[i]) + 1;

        // If we run out of space, just drop the heredocs that don't fit.
        // We need at least len + 1 bytes space since we'll copy len bytes below
        // and later add a null byte at the end.
        if (pos + len + 1 > TREE_SITTER_SERIALIZATION_BUFFER_SIZE) {
            break;
        }

        memcpy(&buffer[pos], state->heredocs[i], len);
        pos += len;
    }

    // Add a null byte at the end to make it easy to detect.
    buffer[pos++] = 0;
    return pos;
}

void tree_sitter_dockerfile_external_scanner_deserialize(void *payload,
                                                         const char *buffer,
                                                         unsigned length) {
    scanner_state *state = payload;
    if (!state)
        return;

    state->in_heredoc = false;
    state->stripping_heredoc = false;
    state->heredoc_count = 0;
    if (!buffer || length < 3 || length > TREE_SITTER_SERIALIZATION_BUFFER_SIZE)
        return;

    unsigned count = 0;
    unsigned pos = 2;
    while (pos < length - 1) {
        const char *end = memchr(&buffer[pos], 0, length - pos);
        if (!end || end == &buffer[pos] || count == MAX_HEREDOCS)
            return;

        size_t len = (size_t)(end - &buffer[pos]) + 1;
        if (len > DEL_SPACE)
            return;
        memcpy(state->heredocs[count++], &buffer[pos], len);
        pos += len;
    }

    if (pos != length - 1 || buffer[pos] != 0)
        return;

    state->in_heredoc = buffer[0];
    state->stripping_heredoc = buffer[1];
    state->heredoc_count = count;
}

static void skip_whitespace(TSLexer *lexer) {
    while (lexer->lookahead != '\0' && lexer->lookahead != '\n' &&
           iswspace(lexer->lookahead))
        lexer->advance(lexer, true);
}

static unsigned encode_utf8(uint32_t ch, char bytes[4]) {
    if (ch <= 0x7f) {
        bytes[0] = (char)ch;
        return 1;
    }
    if (ch <= 0x7ff) {
        bytes[0] = (char)(0xc0 | (ch >> 6));
        bytes[1] = (char)(0x80 | (ch & 0x3f));
        return 2;
    }
    if (ch <= 0xffff) {
        bytes[0] = (char)(0xe0 | (ch >> 12));
        bytes[1] = (char)(0x80 | ((ch >> 6) & 0x3f));
        bytes[2] = (char)(0x80 | (ch & 0x3f));
        return 3;
    }
    bytes[0] = (char)(0xf0 | (ch >> 18));
    bytes[1] = (char)(0x80 | ((ch >> 12) & 0x3f));
    bytes[2] = (char)(0x80 | ((ch >> 6) & 0x3f));
    bytes[3] = (char)(0x80 | (ch & 0x3f));
    return 4;
}

static bool scan_marker(scanner_state *state, TSLexer *lexer) {
    skip_whitespace(lexer);

    if (lexer->lookahead != '<')
        return false;
    lexer->advance(lexer, false);

    if (lexer->lookahead != '<')
        return false;
    lexer->advance(lexer, false);

    bool stripping = false;
    if (lexer->lookahead == '-') {
        stripping = true;
        lexer->advance(lexer, false);
    }

    int32_t quote = 0;
    if (lexer->lookahead == '"' || lexer->lookahead == '\'') {
        quote = lexer->lookahead;
        lexer->advance(lexer, false);
    }

    // Reserve a reasonable amount of space for the heredoc delimiter string.
    // Most heredocs (like EOF, EOT, EOS, FILE, etc.) are pretty short so we'll
    // usually only need a few bytes. We're also limited to less than 1024 bytes
    // by tree-sitter since our state has to fit in
    // TREE_SITTER_SERIALIZATION_BUFFER_SIZE.
    char delimiter[DEL_SPACE];

    // We start recording the actual string at position 1 since we store whether
    // it's a stripping heredoc in the first position (with either a dash or a
    // space).
    unsigned del_idx = 1;

    while (lexer->lookahead != '\0' &&
           (quote ? lexer->lookahead != quote : !iswspace(lexer->lookahead))) {
        if (lexer->lookahead == '\\') {
            lexer->advance(lexer, false);

            if (lexer->lookahead == '\0') {
                return false;
            }
        }

        if (del_idx > 0) {
            char bytes[4];
            unsigned len = encode_utf8(lexer->lookahead, bytes);
            if (del_idx + len >= DEL_SPACE - 2) {
                del_idx = 0;
            } else {
                memcpy(&delimiter[del_idx], bytes, len);
                del_idx += len;
            }
        }
        lexer->advance(lexer, false);
    }

    if (quote) {
        if (lexer->lookahead != quote) {
            return false;
        }
        lexer->advance(lexer, false);
    }

    if (del_idx == 0) {
        lexer->result_symbol = HEREDOC_MARKER;
        return true;
    }

    delimiter[0] = stripping ? '-' : ' ';
    delimiter[del_idx] = '\0';

    if (state->heredoc_count < MAX_HEREDOCS) {
        if (state->heredoc_count == 0)
            state->stripping_heredoc = stripping;
        memcpy(state->heredocs[state->heredoc_count++], delimiter, del_idx + 1);
    }

    lexer->result_symbol = HEREDOC_MARKER;
    return true;
}

static bool scan_content(scanner_state *state, TSLexer *lexer,
                         const bool *valid_symbols) {
    if (state->heredoc_count == 0) {
        state->in_heredoc = false;
        return false;
    }

    state->in_heredoc = true;

    if (state->stripping_heredoc) {
        while (lexer->lookahead == '\t') {
            lexer->advance(lexer, true);
        }
    }

    if (valid_symbols[HEREDOC_END]) {
        const char *remaining = &state->heredocs[0][1];
        size_t left = strlen(remaining);
        while (left > 0 && lexer->lookahead != '\0' && lexer->lookahead != '\n') {
            char bytes[4];
            unsigned len = encode_utf8(lexer->lookahead, bytes);
            if (len > left || memcmp(remaining, bytes, len) != 0)
                break;
            remaining += len;
            left -= len;
            lexer->advance(lexer, false);
        }

        if (left == 0) {
            while (lexer->lookahead == '\r')
                lexer->advance(lexer, false);
        }
        if (left == 0 && (lexer->lookahead == '\n' || lexer->eof(lexer))) {
            lexer->result_symbol = HEREDOC_END;

            state->heredoc_count--;
            memmove(state->heredocs, &state->heredocs[1],
                    state->heredoc_count * sizeof(state->heredocs[0]));

            if (state->heredoc_count > 0) {
                state->stripping_heredoc = state->heredocs[0][0] == '-';
            } else {
                state->in_heredoc = false;
            }

            return true;
        }
    }

    if (!valid_symbols[HEREDOC_LINE])
        return false;

    lexer->result_symbol = HEREDOC_LINE;

    for (;;) {
        switch (lexer->lookahead) {
        case '\0':
            if (lexer->eof(lexer)) {
                state->in_heredoc = false;
                return true;
            }
            lexer->advance(lexer, false);
            break;

        case '\n':
            return true;

        default:
            lexer->advance(lexer, false);
        }
    }
}

bool tree_sitter_dockerfile_external_scanner_scan(void *payload, TSLexer *lexer,
                                                  const bool *valid_symbols) {
    scanner_state *state = payload;
    if (!state)
        return false;

    if (valid_symbols[ERROR_SENTINEL]) {
        if (state->in_heredoc) {
            return scan_content(state, lexer, valid_symbols);
        } else {
            return scan_marker(state, lexer);
        }
    }

    // HEREDOC_NL only matches a linebreak if there are open heredocs. This is
    // necessary to avoid a conflict in the grammar since a normal line break
    // could either be the start of a heredoc or the end of an instruction.
    if (valid_symbols[HEREDOC_NL]) {
        if (state->heredoc_count > 0 && lexer->lookahead == '\n') {
            lexer->result_symbol = HEREDOC_NL;
            lexer->advance(lexer, false);
            return true;
        }
    }

    if (valid_symbols[HEREDOC_MARKER]) {
        return scan_marker(state, lexer);
    }

    if (valid_symbols[HEREDOC_LINE] || valid_symbols[HEREDOC_END]) {
        return scan_content(state, lexer, valid_symbols);
    }

    return false;
}
