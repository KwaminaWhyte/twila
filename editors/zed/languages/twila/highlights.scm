; A later pattern wins over an earlier one.

(identifier) @variable
(type_identifier) @type

(comment) @comment
(doc_comment) @comment.doc

(string) @string
(escape_sequence) @string.escape
(interpolation) @embedded
(interpolation "{" @punctuation.special "}" @punctuation.special)

[(integer) (float)] @number
(color) @string.special
(boolean) @boolean
(none) @constant.builtin
[(self) (it) (app)] @variable.special

; Views and types are capitalised: `Column(...)`, `Todo(title: ...)`.
((identifier) @type
  (#match? @type "^[A-Z]"))

(field_expression field: (identifier) @property)
(implicit_member name: (identifier) @constant @variant)
(case_pattern name: (identifier) @constant @variant)
(binding "$" @operator)

(call_expression function: (identifier) @function
  (#not-match? @function "^[A-Z]"))
(call_expression function: (field_expression field: (identifier) @function))
(call_expression function: (implicit_member name: (identifier) @constant @variant))

(argument label: (identifier) @property)
(sub_pattern label: (identifier) @property)

(function_declaration name: (identifier) @function)
(function_signature name: (identifier) @function)
(parameter name: (identifier) @variable.parameter)
(closure_parameter name: (identifier) @variable.parameter)
(field name: (identifier) @property)
(case_field name: (identifier) @property)
(enum_case name: (identifier) @constant @variant)
(on_declaration event: (identifier) @function)
(generic_parameter name: (identifier) @type)

(type_declaration name: (identifier) @type)
(entity_declaration name: (identifier) @type)
(enum_declaration name: (identifier) @type @enum)
(interface_declaration name: (identifier) @type)
(extern_declaration name: (identifier) @type)
(app_declaration name: (identifier) @type)
(screen_declaration name: (identifier) @type)
(component_declaration name: (identifier) @type)
(game_declaration name: (identifier) @type)
(widget_declaration name: (identifier) @type)

(theme_kind) @keyword
(theme_weight) @constant
(theme_entry name: (identifier) @property)

[
  "app" "screen" "component" "game" "widget" "test" "type" "enum" "entity"
  "interface" "theme" "fn" "let" "var" "state" "stored" "secure" "derived"
  "view" "on" "start" "canvas" "use" "pub" "extern" "module" "bind" "indexed"
  "was" "returns" "if" "else" "match" "for" "in" "while" "return" "try"
  "catch" "throw" "async" "await" "background" "go" "as" "replace" "back"
  "to" "with" "fail" "draw"
] @keyword
[(break_statement) (continue_statement)] @keyword

; `app` as a value, not the declaration.
(app "app" @variable.special)

[
  "=" "+=" "-=" "*=" "/=" "==" "!=" "<=" ">=" "&&" "||" "!" "+" "-" "*" "/"
  "%" "??" "?" ".." "..<" "->" "=>"
] @operator
(binary_expression operator: ["<" ">"] @operator)

["." "?." "," ":"] @punctuation.delimiter
["(" ")" "[" "]" "{" "}"] @punctuation.bracket
(type_arguments ["<" ">"] @punctuation.bracket)
(call_type_arguments ["<" ">"] @punctuation.bracket)
(generic_parameters ["<" ">"] @punctuation.bracket)
(interpolation "{" @punctuation.special "}" @punctuation.special)
