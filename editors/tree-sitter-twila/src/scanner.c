// The parts of Twila's grammar that look ahead: which line breaks end a
// statement (docs/spec/grammar.md §3), which `{` is a body (D1), and which
// `<` opens type arguments (D2). No state is kept between calls.

#include "tree_sitter/parser.h"

enum {
  NEWLINE,
  ARM_NEWLINE,
  CLOSURE_OPEN,
  BODY_OPEN,
  GENERIC_OPEN,
  ERROR_SENTINEL,
};

void *tree_sitter_twila_external_scanner_create(void) { return NULL; }
void tree_sitter_twila_external_scanner_destroy(void *p) { (void)p; }
unsigned tree_sitter_twila_external_scanner_serialize(void *p, char *b) {
  (void)p;
  (void)b;
  return 0;
}
void tree_sitter_twila_external_scanner_deserialize(void *p, const char *b,
                                                    unsigned n) {
  (void)p;
  (void)b;
  (void)n;
}

static void advance(TSLexer *l) { l->advance(l, false); }
static void skip(TSLexer *l) { l->advance(l, true); }

static bool blank(int32_t c) { return c == ' ' || c == '\t' || c == '\r'; }

static bool word_char(int32_t c) {
  return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
         (c >= '0' && c <= '9') || c == '_' || c > 127;
}

static void to_line_end(TSLexer *l) {
  while (!l->eof(l) && l->lookahead != '\n') advance(l);
}

// Is the word ahead exactly `word`? Reads past it.
static bool at_word(TSLexer *l, const char *word) {
  for (; *word; word++) {
    if (l->lookahead != *word) return false;
    advance(l);
  }
  return !word_char(l->lookahead);
}

// At a line break. Does it end the statement? The token stops at the first
// break, so comments after it stay in the tree.
static bool newline(TSLexer *l, bool arms) {
  advance(l);
  l->mark_end(l);
  for (;;) {
    while (blank(l->lookahead) || l->lookahead == '\n') advance(l);
    if (l->lookahead != '/') break;
    advance(l);
    if (l->lookahead != '/') return true;
    to_line_end(l);
  }
  if (l->eof(l)) return false;
  switch (l->lookahead) {
    case '}':
    case ')':
    case ']':
      return false;
    case 'e':
      return !at_word(l, "else");
    case 'c':
      return !at_word(l, "catch");
    case '?':
      advance(l);
      if (l->lookahead != '.') return true;
      // fallthrough
    case '.':
      // A chain goes on (D7), except between arms.
      if (arms) return true;
      advance(l);
      return !word_char(l->lookahead);
    default:
      return true;
  }
}

// Past a string whose opening `"` is ahead, with its interpolations.
static void past_string(TSLexer *l);

// Past the `}` that closes an open `{`. False if there's none.
static bool past_braces(TSLexer *l) {
  unsigned depth = 1;
  while (!l->eof(l)) {
    int32_t c = l->lookahead;
    if (c == '"') {
      past_string(l);
      continue;
    }
    advance(l);
    if (c == '/' && l->lookahead == '/') {
      to_line_end(l);
    } else if (c == '{') {
      depth++;
    } else if (c == '}' && --depth == 0) {
      return true;
    }
  }
  return false;
}

static void past_string(TSLexer *l) {
  advance(l);
  bool triple = false;
  if (l->lookahead == '"') {
    advance(l);
    if (l->lookahead != '"') return;
    advance(l);
    triple = true;
  }
  while (!l->eof(l)) {
    int32_t c = l->lookahead;
    if (c == '\n' && !triple) return;
    advance(l);
    if (c == '\\') {
      if (!l->eof(l)) advance(l);
    } else if (c == '{') {
      if (!past_braces(l)) return;
    } else if (c == '"') {
      if (!triple) return;
      unsigned quotes = 1;
      while (quotes < 3 && l->lookahead == '"') {
        advance(l);
        quotes++;
      }
      if (quotes == 3) return;
    }
  }
}

// D1: in a condition `{` starts the body, unless another `{` comes after its
// `}` on the same line.
static bool is_body(TSLexer *l) {
  if (!past_braces(l)) return true;
  while (blank(l->lookahead)) advance(l);
  return l->lookahead != '{';
}

// D2: `<` opens type arguments when `<types>` is followed by `(`.
static bool is_generic(TSLexer *l) {
  unsigned depth = 1;
  while (!l->eof(l)) {
    int32_t c = l->lookahead;
    if (c == '<') {
      depth++;
    } else if (c == '>') {
      if (--depth == 0) {
        advance(l);
        return l->lookahead == '(';
      }
    } else if (c == '-') {
      advance(l);
      if (l->lookahead != '>') return false;
    } else if (!word_char(c) && !blank(c) && c != '.' && c != ',' &&
               c != '?' && c != '(' && c != ')' && c != '!') {
      return false;
    }
    advance(l);
  }
  return false;
}

bool tree_sitter_twila_external_scanner_scan(void *p, TSLexer *l,
                                             const bool *valid) {
  (void)p;
  // While recovering from an error every token is asked for: leave it to
  // the grammar, except for line breaks, where it can pick up again.
  bool recovering = valid[ERROR_SENTINEL];
  bool lines = valid[NEWLINE] || valid[ARM_NEWLINE];

  while (blank(l->lookahead) || (l->lookahead == '\n' && !lines)) skip(l);

  if (l->lookahead == '\n') {
    bool arms = valid[ARM_NEWLINE] && !valid[NEWLINE];
    if (!newline(l, arms)) return false;
    l->result_symbol = arms ? ARM_NEWLINE : NEWLINE;
    return true;
  }
  if (recovering) return false;

  if (l->lookahead == '{' && (valid[CLOSURE_OPEN] || valid[BODY_OPEN])) {
    advance(l);
    l->mark_end(l);
    bool body =
        valid[BODY_OPEN] && (!valid[CLOSURE_OPEN] || is_body(l));
    l->result_symbol = body ? BODY_OPEN : CLOSURE_OPEN;
    return true;
  }
  if (l->lookahead == '<' && valid[GENERIC_OPEN]) {
    advance(l);
    l->mark_end(l);
    if (!is_generic(l)) return false;
    l->result_symbol = GENERIC_OPEN;
    return true;
  }
  return false;
}
