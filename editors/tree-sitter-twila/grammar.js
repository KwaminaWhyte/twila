/// <reference types="tree-sitter-cli/dsl" />
// Twila's grammar for editors, after docs/spec/grammar.md. The compiler has
// its own parser (crates/twila-syntax); this one is for highlighting, outline
// and indentation, so it accepts a little more than the compiler does.
// Rules that need to look ahead (§3 and §10) are in src/scanner.c.

const PREC = {
  catch: 0,
  or: 1,
  and: 2,
  compare: 3,
  coalesce: 4,
  range: 5,
  add: 6,
  multiply: 7,
  prefix: 8,
  postfix: 9,
};

const sep1 = (rule, by) => seq(rule, repeat(seq(by, rule)));
const commaSep1 = (rule) => seq(sep1(rule, ","), optional(","));
const commaSep = (rule) => optional(commaSep1(rule));

module.exports = grammar({
  name: "twila",

  externals: ($) => [
    // A line break that ends a statement, member or item.
    $._newline,
    // The same between `match` arms, where a line starting with `.` is a new
    // arm and not a chain (D7).
    $._arm_newline,
    // `{` after a value: a trailing block, or the body of an `if` (D1).
    $._closure_open,
    $._body_open,
    // `<` of `json<User>(...)`, not less-than (D2).
    $._generic_open,
    $._error_sentinel,
  ],

  extras: ($) => [/\s/, $.comment, $.doc_comment],

  word: ($) => $.identifier,

  supertypes: ($) => [$._expression, $._statement, $._type],

  rules: {
    source_file: ($) => optional(sep1($._item, $._newline)),

    comment: (_) => token(prec(1, /\/\/([^\/\r\n][^\r\n]*)?/)),
    doc_comment: (_) => token(prec(2, /\/\/\/[^\r\n]*/)),

    identifier: (_) => /[\p{XID_Start}_][\p{XID_Continue}]*/,

    // ---------------------------------------------------------- §4 items

    _item: ($) =>
      choice(
        $.use_declaration,
        $.let_declaration,
        $.function_declaration,
        $.type_declaration,
        $.entity_declaration,
        $.enum_declaration,
        $.interface_declaration,
        $.extern_declaration,
        $.app_declaration,
        $.screen_declaration,
        $.component_declaration,
        $.game_declaration,
        $.widget_declaration,
        $.theme_declaration,
        $.test_declaration,
      ),

    use_declaration: ($) =>
      seq(
        optional("pub"),
        "use",
        choice(
          field("module", $.module_path),
          seq(field("path", $.string), optional($.import_list)),
        ),
      ),
    module_path: ($) => sep1($.identifier, "."),
    import_list: ($) => seq("{", commaSep1($.identifier), "}"),

    let_declaration: ($) =>
      seq(optional("pub"), "let", $._binding),
    var_declaration: ($) => seq("var", $._binding),
    _binding: ($) =>
      seq(
        field("name", $.identifier),
        optional(seq(":", field("type", $._type))),
        "=",
        field("value", $._expression),
      ),

    function_declaration: ($) =>
      seq(optional("pub"), $._function_head, field("body", $.block)),
    function_signature: ($) => $._function_head,
    _function_head: ($) =>
      seq(
        "fn",
        field("name", $.identifier),
        optional($.generic_parameters),
        field("parameters", $.parameters),
        optional($._signature),
      ),
    _signature: ($) =>
      prec.right(
        choice(
          seq("async", optional($._result), optional($._failure)),
          seq($._result, optional($._failure)),
          $._failure,
        ),
      ),
    _result: ($) => prec.right(seq("->", field("result", $._type))),
    _failure: ($) => prec.right(seq("!", field("error", $._type))),

    parameters: ($) => seq("(", commaSep($.parameter), ")"),
    parameter: ($) =>
      seq(
        optional("bind"),
        field("name", choice($.identifier, alias("bind", $.identifier))),
        ":",
        field("type", $._type),
        optional(seq("=", field("default", $._expression))),
      ),

    generic_parameters: ($) =>
      seq("<", sep1($.generic_parameter, ","), ">"),
    generic_parameter: ($) =>
      seq(
        field("name", $.identifier),
        optional(seq(":", sep1($.type_path, "+"))),
      ),

    type_declaration: ($) =>
      seq(optional("pub"), "type", $._adt_head, field("body", $.body)),
    entity_declaration: ($) =>
      seq(
        optional("pub"),
        optional("stored"),
        "entity",
        $._adt_head,
        field("body", $.body),
      ),
    enum_declaration: ($) =>
      seq(optional("pub"), "enum", $._adt_head, field("body", $.enum_body)),
    _adt_head: ($) =>
      seq(
        field("name", $.identifier),
        optional($.generic_parameters),
        optional($.conformance),
      ),
    conformance: ($) => seq(":", sep1($.type_path, ",")),

    body: ($) =>
      seq(
        "{",
        optional(sep1(choice($.field, $.function_declaration), $._newline)),
        "}",
      ),
    enum_body: ($) =>
      seq(
        "{",
        optional(sep1(choice($.enum_case, $.function_declaration), $._newline)),
        "}",
      ),
    field: ($) =>
      seq(
        optional("pub"),
        optional("indexed"),
        optional(choice("var", "let")),
        field("name", $._member_name),
        ":",
        field("type", $._type),
        optional(seq("=", field("default", $._expression))),
        optional(seq("was", field("old_name", $.identifier))),
      ),
    _member_name: ($) =>
      choice($.identifier, alias("indexed", $.identifier)),
    enum_case: ($) =>
      seq(
        field("name", $.identifier),
        optional(seq("(", commaSep1($.case_field), ")")),
      ),
    case_field: ($) =>
      seq(field("name", $.identifier), ":", field("type", $._type)),

    interface_declaration: ($) =>
      seq(
        optional("pub"),
        "interface",
        field("name", $.identifier),
        optional($.generic_parameters),
        field("body", $.interface_body),
      ),
    interface_body: ($) =>
      seq(
        "{",
        optional(sep1(choice($.field, $.function_signature), $._newline)),
        "}",
      ),

    extern_declaration: ($) =>
      seq(
        optional("pub"),
        "extern",
        choice("module", "component"),
        field("name", $.identifier),
        field("body", $.extern_body),
      ),
    extern_body: ($) =>
      seq("{", optional(sep1($.function_signature, $._newline)), "}"),

    theme_declaration: ($) =>
      seq(optional("pub"), "theme", field("body", $.theme_body)),
    theme_body: ($) =>
      seq("{", optional(sep1($.theme_entry, $._newline)), "}"),
    theme_entry: ($) =>
      seq(
        field("kind", alias($.identifier, $.theme_kind)),
        field("name", $.identifier),
        "=",
        field(
          "value",
          choice(
            seq($.color, optional(seq("/", $.color))),
            seq($._number, repeat(alias($.identifier, $.theme_weight))),
          ),
        ),
      ),
    color: (_) => /#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?/,

    test_declaration: ($) =>
      seq(
        optional("pub"),
        "test",
        field("name", $.string),
        field("body", $.block),
      ),

    // ------------------------------------------------------------- §5 UI

    app_declaration: ($) =>
      seq(optional("pub"), "app", $._ui_head, field("body", $.member_block)),
    component_declaration: ($) =>
      seq(
        optional("pub"),
        "component",
        $._ui_head,
        field("body", $.member_block),
      ),
    game_declaration: ($) =>
      seq(optional("pub"), "game", $._ui_head, field("body", $.member_block)),
    widget_declaration: ($) =>
      seq(optional("pub"), "widget", $._ui_head, field("body", $.member_block)),
    screen_declaration: ($) =>
      seq(
        optional("pub"),
        "screen",
        $._ui_head,
        optional(seq("returns", field("result", $._type))),
        field("body", $.member_block),
      ),
    _ui_head: ($) =>
      seq(
        field("name", $.identifier),
        optional(field("parameters", $.parameters)),
      ),

    member_block: ($) =>
      seq("{", optional(sep1($._member, $._newline)), "}"),
    _member: ($) =>
      choice(
        $.state_declaration,
        $.derived_declaration,
        $.view_declaration,
        $.on_declaration,
        $.function_declaration,
        $.let_declaration,
        $.start_declaration,
        $.canvas_declaration,
      ),
    state_declaration: ($) =>
      seq(optional("secure"), optional("stored"), "state", $._binding),
    derived_declaration: ($) => seq("derived", $._binding),
    view_declaration: ($) => seq("view", field("body", $.block)),
    on_declaration: ($) =>
      seq(
        "on",
        field("event", $.identifier),
        optional(field("parameters", $.arguments)),
        field("body", $.block),
      ),
    start_declaration: ($) => seq("start", $.screen_target),
    canvas_declaration: ($) => seq("canvas", $.arguments),

    // ---------------------------------------------------------- §6 types

    _type: ($) =>
      choice($.type_path, $.function_type, $.parenthesized_type, $.optional_type),
    optional_type: ($) =>
      prec(2, seq(choice($.type_path, $.parenthesized_type), "?")),
    parenthesized_type: ($) => seq("(", $._type, ")"),
    type_path: ($) =>
      prec.right(
        seq(
          sep1(alias($.identifier, $.type_identifier), "."),
          optional($.type_arguments),
        ),
      ),
    type_arguments: ($) => seq("<", sep1($._type, ","), ">"),
    function_type: ($) =>
      prec.right(
        seq("fn", "(", commaSep($._type), ")", optional($._signature)),
      ),

    // ----------------------------------------------------- §7 statements

    block: ($) => seq("{", optional($._statements), "}"),
    // The body of an `if`, `for`, `while` or `match` arm: its `{` is told
    // from a trailing block's by the scanner.
    _body: ($) =>
      seq(alias($._body_open, "{"), optional($._statements), "}"),
    _statements: ($) => sep1($._statement, $._newline),

    _statement: ($) =>
      choice(
        $.let_declaration,
        $.var_declaration,
        $.assignment,
        $.for_statement,
        $.while_statement,
        $.break_statement,
        $.continue_statement,
        $.return_statement,
        $.throw_statement,
        $.go_statement,
        $.replace_statement,
        $.back_statement,
        $.draw_statement,
        $.expression_statement,
      ),

    expression_statement: ($) => $._expression,
    assignment: ($) =>
      seq(
        field("left", $._expression),
        field("operator", choice("=", "+=", "-=", "*=", "/=")),
        field("right", $._expression),
      ),
    for_statement: ($) =>
      seq(
        "for",
        field("name", $.identifier),
        optional(seq(",", field("name", $.identifier))),
        "in",
        field("in", $._expression),
        field("body", alias($._body, $.block)),
      ),
    while_statement: ($) =>
      seq(
        "while",
        field("condition", $._expression),
        field("body", alias($._body, $.block)),
      ),
    break_statement: (_) => "break",
    continue_statement: (_) => "continue",
    return_statement: ($) => seq("return", optional($._expression)),
    throw_statement: ($) => seq("throw", $._expression),
    go_statement: ($) => $._go,
    _go: ($) =>
      prec.right(
        seq("go", $.screen_target, optional(seq("as", $._expression))),
      ),
    replace_statement: ($) => seq("replace", $.screen_target),
    back_statement: ($) =>
      seq(
        "back",
        optional(choice(seq("to", $.type_path), seq("with", $._expression))),
      ),
    draw_statement: ($) => seq("draw", $._expression),
    screen_target: ($) =>
      prec.right(
        seq(field("name", $.type_path), optional($.arguments)),
      ),

    // ---------------------------------------------------- §8 expressions

    _expression: ($) =>
      choice(
        $.catch_expression,
        $.binary_expression,
        $.unary_expression,
        $.await_go_expression,
        $.field_expression,
        $.call_expression,
        $.index_expression,
        $._name,
        $.self,
        $.app,
        $.it,
        $.implicit_member,
        $.binding,
        $.integer,
        $.float,
        $.string,
        $.boolean,
        $.none,
        $.parenthesized_expression,
        $.point,
        $.list,
        $.map,
        $.closure,
        $.if_expression,
        $.match_expression,
        $.background_expression,
        $.fail_expression,
      ),

    // `draw` and `throw` are words only before a value.
    _name: ($) =>
      choice(
        $.identifier,
        prec(PREC.postfix + 1, alias("draw", $.identifier)),
        prec(-1, alias("throw", $.identifier)),
      ),
    self: (_) => "self",
    app: (_) => "app",
    it: (_) => "it",
    none: (_) => "none",
    boolean: (_) => choice("true", "false"),

    catch_expression: ($) =>
      prec.left(
        PREC.catch,
        seq(
          field("value", $._expression),
          "catch",
          optional(field("name", $.identifier)),
          field("body", $.block),
        ),
      ),

    binary_expression: ($) =>
      choice(
        ...[
          ["||", PREC.or],
          ["&&", PREC.and],
          ["==", PREC.compare],
          ["!=", PREC.compare],
          ["<", PREC.compare],
          [">", PREC.compare],
          ["<=", PREC.compare],
          [">=", PREC.compare],
          ["..", PREC.range],
          ["..<", PREC.range],
          ["+", PREC.add],
          ["-", PREC.add],
          ["*", PREC.multiply],
          ["/", PREC.multiply],
          ["%", PREC.multiply],
        ].map(([op, p]) =>
          prec.left(
            p,
            seq(
              field("left", $._expression),
              field("operator", op),
              field("right", $._expression),
            ),
          ),
        ),
        prec.right(
          PREC.coalesce,
          seq(
            field("left", $._expression),
            field("operator", "??"),
            field("right", $._expression),
          ),
        ),
      ),

    unary_expression: ($) =>
      prec(
        PREC.prefix,
        seq(
          field("operator", choice("!", "-", "try", "await")),
          $._expression,
        ),
      ),
    // `await go PickPayee()`: what the screen hands back.
    await_go_expression: ($) => prec(PREC.prefix, seq("await", $._go)),

    field_expression: ($) =>
      prec.left(
        PREC.postfix,
        seq(
          field("value", $._expression),
          choice(".", "?."),
          field("field", $.identifier),
        ),
      ),

    call_expression: ($) =>
      prec.right(
        PREC.postfix,
        seq(
          field("function", $._expression),
          choice(
            seq(
              optional(field("type_arguments", $.call_type_arguments)),
              field("arguments", $.arguments),
              optional(field("block", $.closure)),
            ),
            field("block", $.closure),
          ),
        ),
      ),
    call_type_arguments: ($) =>
      seq(alias($._generic_open, "<"), sep1($._type, ","), ">"),

    index_expression: ($) =>
      prec.left(
        PREC.postfix,
        seq(field("value", $._expression), "[", field("index", $._expression), "]"),
      ),

    arguments: ($) => seq("(", commaSep($.argument), ")"),
    argument: ($) =>
      seq(
        optional(seq(field("label", $._label), ":")),
        field("value", $._expression),
      ),
    // Any word can be a label. The ones listed start a value too.
    _label: ($) =>
      choice(
        $.identifier,
        alias(
          choice(
            "app", "if", "match", "try", "await", "background", "fail",
            "true", "false", "none", "it", "self", "draw", "throw",
          ),
          $.identifier,
        ),
      ),

    // `.name` alone: an enum case, theme token or key path.
    implicit_member: ($) => seq(".", field("name", $.identifier)),
    binding: ($) => seq("$", choice($.identifier, $.app, $.self)),
    parenthesized_expression: ($) => seq("(", $._expression, ")"),
    point: ($) => seq("(", $._expression, ",", $._expression, ")"),
    list: ($) => seq("[", commaSep($._expression), "]"),
    map: ($) => seq("[", choice(":", commaSep1($.map_entry)), "]"),
    map_entry: ($) =>
      seq(field("key", $._expression), ":", field("value", $._expression)),

    closure: ($) =>
      seq(
        alias($._closure_open, "{"),
        optional($.closure_parameters),
        optional($._statements),
        "}",
      ),
    closure_parameters: ($) => seq(sep1($.closure_parameter, ","), "in"),
    closure_parameter: ($) => seq(optional("$"), field("name", $.identifier)),

    if_expression: ($) =>
      prec.right(
        seq(
          "if",
          field("condition", choice($._expression, $.let_condition)),
          field("then", alias($._body, $.block)),
          optional(
            seq("else", field("else", choice($.if_expression, $.block))),
          ),
        ),
      ),
    let_condition: ($) =>
      seq(
        "let",
        field("pattern", choice($.identifier, $.case_pattern, $.string)),
        "=",
        field("value", $._expression),
      ),

    match_expression: ($) =>
      seq(
        "match",
        field("value", $._expression),
        field("body", $.match_body),
      ),
    match_body: ($) =>
      seq(
        alias($._body_open, "{"),
        optional(sep1($.match_arm, $._arm_newline)),
        "}",
      ),
    match_arm: ($) =>
      seq(
        sep1($._pattern, ","),
        "=>",
        field("body", choice(alias($._body, $.block), $._statement)),
      ),

    background_expression: ($) => seq("background", $.block),
    fail_expression: ($) => seq("fail", $.arguments),

    // -------------------------------------------------------- §9 patterns

    _pattern: ($) =>
      choice($.case_pattern, $.literal_pattern, $.wildcard),
    wildcard: (_) => "_",
    literal_pattern: ($) =>
      choice(seq(optional("-"), $._number), $.string, $.boolean, $.none),
    case_pattern: ($) =>
      seq(
        ".",
        field("name", $.identifier),
        optional(seq("(", commaSep1($.sub_pattern), ")")),
      ),
    sub_pattern: ($) =>
      seq(
        optional(seq(field("label", $.identifier), ":")),
        choice(field("name", $.identifier), $.wildcard),
      ),

    // -------------------------------------------------------- §2 literals

    _number: ($) => choice($.integer, $.float),
    integer: (_) => /[0-9][0-9_]*/,
    float: (_) => /[0-9][0-9_]*\.[0-9][0-9_]*/,

    string: ($) =>
      choice(
        seq(
          '"',
          repeat(
            choice(
              alias($._string_text, $.string_content),
              $.escape_sequence,
              $.interpolation,
            ),
          ),
          token.immediate('"'),
        ),
        seq(
          '"""',
          repeat(
            choice(
              alias($._multiline_text, $.string_content),
              $.escape_sequence,
              $.interpolation,
            ),
          ),
          token.immediate(prec(4, '"""')),
        ),
      ),
    _string_text: (_) => token.immediate(prec(3, /[^"\\{}\r\n]+/)),
    _multiline_text: (_) =>
      token.immediate(prec(3, choice(/[^"\\{}]+/, /"/, /""/))),
    escape_sequence: (_) =>
      token.immediate(prec(3, /\\(["\\ntr{}]|u\{[0-9A-Fa-f]+\})/)),
    interpolation: ($) =>
      seq(token.immediate(prec(3, "{")), optional($._expression), "}"),
  },
});
