# Kente grammar (draft v0)

**Status:** draft for review. Not frozen. Phase 1 (lexer and parser) starts only after this is reviewed.

**Scope:** every construct used in `examples/*.kn`, plus the constructs shown in `docs/02-language.md` (marked *docs* in the coverage notes). Productions marked `/* assumed */` aren't shown in either place but are needed for a usable language; each one is listed in the questions at the end so it can be confirmed or changed.

**Names:** "Kente", `.kn` and `kente` are placeholders (docs/02 §17).

## Contents

1. [Notation](#1-notation)
2. [Lexical grammar](#2-lexical-grammar)
3. [Newlines](#3-newlines)
4. [Files and items](#4-files-and-items)
5. [UI and game declarations](#5-ui-and-game-declarations)
6. [Types](#6-types)
7. [Statements](#7-statements)
8. [Expressions](#8-expressions)
9. [Patterns](#9-patterns)
10. [Disambiguation rules](#10-disambiguation-rules)
11. [Coverage of the examples](#11-coverage-of-the-examples)
12. [Questions for Kwamina](#12-questions-for-kwamina)

---

## 1. Notation

W3C-style EBNF, chosen because Kente itself uses `{ }` heavily, so ISO EBNF's `{ }` repetition would be confusing.

| Notation | Meaning |
|---|---|
| `Rule ::= ...` | definition |
| `'text'` | a terminal, exactly as written |
| `A B` | A then B |
| `A \| B` | A or B |
| `A?` `A*` `A+` | optional, zero or more, one or more |
| `( ... )` | grouping |
| `[a-z]` | a character class (lexical rules only) |
| `NL` | one or more line breaks that survive the rules in §3 |
| `SAME` | the next token must be on the same line as the previous one |
| `/* ... */` | a comment about the rule |

Rules in §2 work on characters; everything after works on tokens. Rule names in `UpperCamelCase`.

---

## 2. Lexical grammar

### 2.1 Source text

Source files are UTF-8. Non-ASCII characters are allowed only in strings and comments (see Q20 for identifiers).

```ebnf
Whitespace   ::= ( ' ' | '\t' )+                 /* not significant */
LineBreak    ::= '\n' | '\r\n'                   /* becomes NL, see §3 */
Comment      ::= '//' [^\n]*                     /* to end of line; dropped */
```

### 2.2 Identifiers and keywords

```ebnf
Ident        ::= [A-Za-z_] [A-Za-z0-9_]*         /* but not a ReservedWord */
```

**Reserved words** (docs/02 §15). These can't be used as identifiers, except as argument labels (§8.4) and member names after `.` (§8.3):

```
app screen component game test type enum entity interface theme fn let var
state stored derived view on use pub extern if else match for in while return
try catch async await background go replace back fail true false none it self
```

**Contextual words.** Used by the examples or docs but not in the §15 list. Here they're ordinary identifiers that mean something special only in the position shown (see Q1):

| Word | Special only in | Seen in |
|---|---|---|
| `start` | `StartDecl`, as an `app` member | checkout.kn:41, dodge.kn:6 |
| `bind` | before a parameter name (`Param`) | todos.kn:38 |
| `draw` | `DrawStmt`, at the start of a statement in a `game` view | dodge.kn:50-51 |
| `canvas` | `CanvasDecl`, as a `game` member | dodge.kn:22 |
| `to` | `back to Screen` | docs §12 |
| `module` | `extern module` | docs §14 |
| `color` `text` `radius` | theme entries | docs §12 |
| event names (`appear`, `tick`, ...) | after `on` | dodge.kn:29, 59 |

Type names such as `Int`, `String`, `List` are ordinary identifiers. Case matters: `screen` is a keyword, `Screen` is a view.

### 2.3 Literals

```ebnf
IntLit       ::= Digit ( Digit | '_' )*
FloatLit     ::= IntLit '.' Digit ( Digit | '_' )*  /* digit required after '.': `2.abs()` is a call, `20..340` is a range */
Digit        ::= [0-9]

ColorLit     ::= '#' Hex Hex Hex Hex Hex Hex ( Hex Hex )?   /* theme only so far (docs §12) */
Hex          ::= [0-9A-Fa-f]

StringLit    ::= '"' StrPart* '"'
StrPart      ::= StrChar | Escape | Interp
StrChar      ::= [^"\\{}\n]
Escape       ::= '\\' ( '"' | '\\' | 'n' | 't' | 'r' | '{' | '}' | 'u{' Hex+ '}' )   /* assumed, Q19 */
Interp       ::= '{' Expr '}'                    /* the lexer switches back to code mode; braces nest */

MultiStringLit ::= '"""' LineBreak ( MStrPart | LineBreak )* '"""'
MStrPart     ::= [^"\\{}] | '"' | '""' | Escape | Interp   /* shared indentation is stripped (docs §1) */
```

The lexer emits a string as `StringStart`, then alternating `StringText` and interpolation tokens, then `StringEnd`. That keeps the CST lossless and lets interpolated expressions get full error recovery.

### 2.4 Operators and punctuation

Longest match wins.

```
+  -  *  /  %  !  ?  ??  ?.  ..  =  +=  -=  *=  /=
== !=  <  >  <=  >=  &&  ||  ->  =>  .  ,  :  $  (  )  [  ]  {  }
```

`%`, `<`, `<=`, `>=`, `==`, `!=`, `&&`, `||`, `-=`, `*=`, `/=` are `/* assumed */`: not used in the examples or docs (Q16).

---

## 3. Newlines

Kente has no semicolons; a line break ends a statement, member, field, enum case or match arm. To keep that predictable, the lexer **drops** a line break (it doesn't become `NL`) when:

1. it's inside `( )` or `[ ]`, and not inside a `{ }` opened within them (multi-line argument lists and list literals, checkout.kn:35-38);
2. the last token on the line can't end a statement: a binary or assignment operator, `,`, `.`, `?.`, `(`, `[`, `{`, `->`, `=>`, `:`, `in`, `!`, `try`, `await`, `catch`;
3. the next token is `else`, `catch`, `}`, `)` or `]`.

Several line breaks in a row become one `NL`. `NL` right after `{` or right before `}` is ignored by every block rule below.

Consequences:

- A method chain may break **after** a dot (`items.\n  filter`), never **before** one. A line starting with `.` is always a new statement or a new match arm (checkout.kn:68-74 depends on this). See Q11.
- `a\n- b` is two statements, the second an unused `-b` (a warning, later).
- A call's `(`, a trailing block's `{` and an index's `[` must be on the same line as what comes before them (`SAME`); otherwise they start something new.

---

## 4. Files and items

```ebnf
File         ::= NL? ( Item ( NL Item )* )? NL?

Item         ::= 'pub'? ( UseDecl | LetDecl | FnDecl | TypeDecl | EnumDecl
                        | EntityDecl | InterfaceDecl | ExternDecl
                        | AppDecl | ScreenDecl | ComponentDecl | GameDecl
                        | ThemeDecl | TestDecl )

UseDecl      ::= 'use' ( ModulePath | StringLit ImportList? )
ModulePath   ::= Ident ( '.' Ident )*            /* docs only show one segment: `use http` */
ImportList   ::= '{' Ident ( ',' Ident )* ','? '}'

LetDecl      ::= 'let' Ident ( ':' Type )? '=' Expr            /* top level: checkout.kn:35, Q14 */

FnDecl       ::= 'fn' Ident GenericParams? ParamList FnSig Block
FnSig        ::= 'async'? ( '->' Type )? ( '!' Type )?          /* checkout.kn:29, 81; Q12 */
ParamList    ::= '(' ( Param ( ',' Param )* ','? )? ')'
Param        ::= 'bind'? Ident ':' Type ( '=' Expr )?           /* `bind`: todos.kn:38 */
GenericParams ::= '<' GenericParam ( ',' GenericParam )* '>'
GenericParam ::= Ident ( ':' TypePath ( '+' TypePath )* )?      /* `+` for several bounds is assumed, Q16 */

TypeDecl     ::= 'type' Ident GenericParams? Conformance? '{' NL? ( Field ( NL Field )* )? NL? '}'
Conformance  ::= ':' TypePath ( ',' TypePath )*                 /* docs §9: `type Product: Priced` */
Field        ::= Ident ':' Type ( '=' Expr )?                   /* todos.kn:4-7 */

EnumDecl     ::= 'enum' Ident GenericParams? '{' NL? ( EnumCase ( NL EnumCase )* )? NL? '}'
EnumCase     ::= Ident ( '(' Field ( ',' Field )* ','? ')' )?   /* checkout.kn:22-27 */

EntityDecl   ::= 'entity' Ident GenericParams? Conformance? '{' NL? ( EntityField ( NL EntityField )* )? NL? '}'
EntityField  ::= ( 'var' | 'let' ) Ident ':' Type ( '=' Expr )? /* docs §10; `let` is assumed, Q13 */

InterfaceDecl ::= 'interface' Ident GenericParams? '{' NL? ( InterfaceMember ( NL InterfaceMember )* )? NL? '}'
InterfaceMember ::= Field | 'fn' Ident GenericParams? ParamList FnSig   /* fn requirements assumed, Q13 */

ExternDecl   ::= 'extern' ( 'module' | 'component' ) Ident '{' NL? ( ExternFn ( NL ExternFn )* )? NL? '}'
ExternFn     ::= 'fn' Ident ParamList FnSig                     /* no body, docs §14 */

ThemeDecl    ::= 'theme' '{' NL? ( ThemeEntry ( NL ThemeEntry )* )? NL? '}'
ThemeEntry   ::= ThemeKind Ident '=' ThemeValue
ThemeKind    ::= Ident                           /* `color` | `text` | `radius` so far; Q18 */
ThemeValue   ::= ColorLit ( '/' ColorLit )?      /* light / dark */
               | Number Ident*                   /* `28 bold` */
Number       ::= IntLit | FloatLit

TestDecl     ::= 'test' StringLit Block          /* docs/05 §4 */
```

---

## 5. UI and game declarations

```ebnf
AppDecl      ::= 'app' Ident MemberBlock
ScreenDecl   ::= 'screen' Ident ParamList? MemberBlock          /* dodge.kn:9 has no params */
ComponentDecl ::= 'component' Ident ParamList? MemberBlock
GameDecl     ::= 'game' Ident ParamList? MemberBlock

MemberBlock  ::= '{' NL? ( Member ( NL Member )* )? NL? '}'

Member       ::= StateDecl | DerivedDecl | ViewDecl | OnDecl | FnDecl
               | LetDecl                         /* assumed, Q14 */
               | StartDecl                       /* `app` only */
               | CanvasDecl                      /* `game` only */

StateDecl    ::= 'stored'? 'state' Ident ( ':' Type )? '=' Expr
DerivedDecl  ::= 'derived' Ident ( ':' Type )? '=' Expr
ViewDecl     ::= 'view' Block
OnDecl       ::= 'on' EventName ( '(' Ident ( ',' Ident )* ')' )? Block
EventName    ::= Ident | 'background'                           /* `on background` (docs §12) reuses the keyword */
StartDecl    ::= 'start' ScreenTarget                           /* checkout.kn:41, dodge.kn:6 */
CanvasDecl   ::= 'canvas' SAME ArgList                          /* dodge.kn:22, Q4 */
```

Which members are allowed where (for example, `start` only in `app`, `canvas` only in `game`, an `app` with both `view` and `start`) is checked after parsing, so the error can say what to do instead of "unexpected token".

A `view` block uses the ordinary `Block` grammar. Each expression statement in it is one child view; `if`, `match` and `for` (Q8) choose children; `draw` adds a scene object in a `game`. The checker, not the parser, rejects state changes in a view (E0411).

---

## 6. Types

```ebnf
Type         ::= TypeAtom '?'?                   /* `String?` docs §2 */
TypeAtom     ::= TypePath GenericArgs?
               | '(' Type ',' Type ( ',' Type )* ')'           /* tuple type, assumed: Q5 */
TypePath     ::= Ident ( '.' Ident )*
GenericArgs  ::= '<' Type ( ',' Type )* '>'
```

`T ! E` appears only in `FnSig`, not inside other types (Q12). No function types yet (Q15).

---

## 7. Statements

```ebnf
Block        ::= '{' NL? ( Stmt ( NL Stmt )* )? NL? '}'

Stmt         ::= LetStmt | VarStmt | AssignStmt | ForStmt | WhileStmt
               | ReturnStmt | NavStmt | DrawStmt | ExprStmt

LetStmt      ::= 'let' Ident ( ':' Type )? '=' Expr
VarStmt      ::= 'var' Ident ( ':' Type )? '=' Expr
AssignStmt   ::= Place AssignOp Expr
AssignOp     ::= '=' | '+=' | '-=' | '*=' | '/='                /* `-=` `*=` `/=` assumed */
Place        ::= ( Ident | 'self' | 'app' ) ( '.' Name )*       /* `ship.x`, `app.best`; indexing: Q16 */

ForStmt      ::= 'for' Ident 'in' CondExpr Block
WhileStmt    ::= 'while' CondExpr Block
ReturnStmt   ::= 'return' ( SAME Expr )?
NavStmt      ::= 'go' ScreenTarget
               | 'replace' ScreenTarget
               | 'back' ( SAME 'to' TypePath )?
ScreenTarget ::= TypePath ( SAME ArgList )?                     /* `go Play`, `replace GameOver(score: ...)` */
DrawStmt     ::= 'draw' Expr                                    /* dodge.kn:50-51 */
ExprStmt     ::= Expr                                           /* not starting with '{' */
```

`if` and `match` are expressions (they produce values in `fn` bodies and children in views), so they reach `Stmt` through `ExprStmt`.

A statement can't start with `{`: a bare block or closure there would do nothing, and forbidding it is what makes D1 work.

---

## 8. Expressions

### 8.1 Precedence (tightest first)

| Level | Operators | Associativity | Seen in |
|---|---|---|---|
| 1 | postfix: `.name`, `?.name`, call `(...)`, generic call `<T>(...)`, trailing block `{...}` | left | everywhere |
| 2 | prefix: `!` `-` `try` `await` | right | todos.kn:13, dodge.kn:34, checkout.kn:31 |
| 3 | `*` `/` `%` | left | dodge.kn:31 |
| 4 | `+` `-` | left | dodge.kn:38 |
| 5 | `..` | none | dodge.kn:34 |
| 6 | `??` | right | docs §4 |
| 7 | `==` `!=` `<` `>` `<=` `>=` | none | counter.kn:10, dodge.kn:40 |
| 8 | `&&` | left | assumed |
| 9 | `\|\|` | left | assumed |
| 10 | `catch name { ... }` (postfix, applies to everything on its left) | none | checkout.kn:83 |

### 8.2 Grammar

```ebnf
Expr         ::= OrExpr ( 'catch' Ident? Block )?              /* binding optional? Q10 */
OrExpr       ::= AndExpr ( '||' AndExpr )*
AndExpr      ::= CmpExpr ( '&&' CmpExpr )*
CmpExpr      ::= CoalesceExpr ( CmpOp CoalesceExpr )?
CmpOp        ::= '==' | '!=' | '<' | '>' | '<=' | '>='
CoalesceExpr ::= RangeExpr ( '??' CoalesceExpr )?
RangeExpr    ::= AddExpr ( '..' AddExpr )?                      /* inclusive or exclusive? Q6 */
AddExpr      ::= MulExpr ( ( '+' | '-' ) MulExpr )*
MulExpr      ::= PrefixExpr ( ( '*' | '/' | '%' ) PrefixExpr )*
PrefixExpr   ::= ( '!' | '-' | 'try' | 'await' )* PostfixExpr  /* Q9 on how far try/await reach */

PostfixExpr  ::= Primary Postfix*
Postfix      ::= '.' Name
               | '?.' Name
               | SAME GenericArgs? SAME ArgList                 /* generic call only by D2 */
               | SAME TrailingBlock                             /* D1 inside conditions */

Primary      ::= Literal
               | Ident | 'it' | 'self' | 'app'                  /* `app.best`, dodge.kn:14 */
               | ImplicitMember
               | Binding
               | '(' Expr ')'
               | Tuple
               | ListLit
               | IfExpr | MatchExpr
               | 'background' SAME Block                        /* docs §8 */
               | 'fail' SAME '(' Expr ')'                        /* docs §7 */
               | Closure                                        /* never at statement start */

Literal      ::= IntLit | FloatLit | StringLit | MultiStringLit | 'true' | 'false' | 'none'
ImplicitMember ::= '.' Name                                     /* `.center`, `.idle`, and key paths `.price`: D3 */
Binding      ::= '$' Ident ( '.' Name )*                         /* `$draft`, `$todo.done` */
Tuple        ::= '(' Expr ',' Expr ( ',' Expr )* ','? ')'       /* `(180, 560)`: Q5 */
ListLit      ::= '[' ( Expr ( ',' Expr )* ','? )? ']'          /* trailing comma: checkout.kn:37 */
Name         ::= Ident | ReservedWord                           /* after '.', any word is a member name */
```

### 8.3 Calls, arguments and trailing blocks

```ebnf
ArgList      ::= '(' ( Arg ( ',' Arg )* ','? )? ')'
Arg          ::= ( Label ':' )? Expr
Label        ::= Ident | ReservedWord                           /* `on: $settings.notify` (docs §12) */

TrailingBlock ::= '{' ( ClosureParams 'in' )? NL? ( Stmt ( NL Stmt )* )? NL? '}'
Closure      ::= TrailingBlock                                  /* `{ x in x * 2 }` as a value */
ClosureParams ::= ClosureParam ( ',' ClosureParam )*
ClosureParam ::= Ident | '$' Ident                              /* `$todo in`, todos.kn:25 */
```

The parser accepts any mix of positional and labelled arguments; the **call rule** (only the first argument may be positional, docs §6) is checked afterwards so the error can offer a fix-it. dodge.kn:31 breaks this rule (Q3).

A trailing block is parsed the same way whether it becomes view children (`Column { ... }`), a handler (`Button { ... }`) or a closure (`todos.count { ... }`). The callee's type decides which, during type checking (Q7).

To tell `{ item in ... }` from a block that starts with a statement, the parser looks ahead from `{` for `ClosureParams 'in'`. No statement can start with `name in` or `name, name`, so this never misreads a block.

### 8.4 `if` and `match`

```ebnf
IfExpr       ::= 'if' Condition Block ( 'else' ( IfExpr | Block ) )?
Condition    ::= 'let' Ident '=' CondExpr                       /* `if let e = user.email`, docs §4 */
               | CondExpr
CondExpr     ::= Expr                                           /* parsed under rule D1 */

MatchExpr    ::= 'match' CondExpr '{' NL? ( Arm ( NL Arm )* )? NL? '}'
Arm          ::= Pattern ( ',' Pattern )* '=>' ArmBody          /* `.idle, .loading =>`, docs §5 */
ArmBody      ::= Expr | AssignStmt | NavStmt | ReturnStmt | DrawStmt   /* one statement; Q8 */
```

---

## 9. Patterns

```ebnf
Pattern      ::= '.' Name ( '(' SubPattern ( ',' SubPattern )* ','? ')' )?   /* `.paid(receipt)` */
               | Literal
               | '_'                                            /* assumed: catch-all, Q8 */
SubPattern   ::= Ident | '_'
```

Only enum-case patterns appear in the examples and docs. Whether `.paid(receipt)` binds by position or by the field's label is Q8.

---

## 10. Disambiguation rules

**D1. Blocks after a condition.** In `if`, `while`, `for ... in` and `match` heads, a `{` starts the body, not a trailing block. One exception keeps dodge.kn:42 valid as written: if that `{ ... }` is followed on the same line by another `{`, the first one is a trailing block on the condition's last call or member, and the second is the body.

```kn
if todos.isEmpty { ... } else { ... }     // body: todos.kn:22
if rocks.any { it.hits(ship) } { ... }    // trailing block, then body: dodge.kn:42
```

To decide without backtracking, the parser finds the matching `}` by counting braces in the token stream (strings are already single tokens), then looks at the next token. This is the one place the parser needs more than bounded lookahead. See Q2 for the simpler alternative.

**D2. `<` after a name.** After `Name` in an expression, `<` starts generic arguments only if `< Type (, Type)* >` parses and is followed directly (`SAME`) by `(`. Otherwise it's less-than. `res.json<Receipt>()` (checkout.kn:32) is a generic call; `a < b` is a comparison. Comparisons don't chain (level 7), so the only inputs this could misread, like `a < b > (c)`, were already invalid.

**D3. `.name` with no receiver.** `ImplicitMember` covers enum cases (`.idle`), theme tokens (`.title`), argument values (`.center`) and key paths (`.price` in `cart.sum(.price)`). The parser builds one node; the type checker decides which it is from the expected type.

**D4. Statements that start with a word.** `start`, `draw`, `go`, `replace` and `back` begin a statement only where §5/§7 allow it and when the next token is on the same line. `back` alone is a statement; `back to Menu` pops to a screen.

**D5. `!` in two roles.** In expressions `!` is prefix "not" (`!it.done`). In `FnSig` it separates the result from the error type (`-> Receipt ! HttpError`). The parser knows which from position; there's no postfix or infix `!` in expressions.

**D6. Tuples and parentheses.** `(e)` is grouping; `(e, e, ...)` is a tuple. One-element tuples don't exist.

---

## 11. Coverage of the examples

Every line of the four examples that uses a construct, and the rule that covers it.

| Where | Construct | Rule |
|---|---|---|
| counter.kn:1 | line comment | `Comment` |
| counter.kn:3 | `app Counter { ... }` | `AppDecl` |
| counter.kn:4 | `state count = 0` | `StateDecl` |
| counter.kn:6 | `view { ... }` | `ViewDecl` |
| counter.kn:7 | `Column(gap: 16, align: .center) { ... }` | `ArgList`, `ImplicitMember`, `TrailingBlock` |
| counter.kn:8 | `"Tapped {count} times"` | `StringLit`, `Interp` |
| counter.kn:9 | `Button("Tap me") { count += 1 }` | `TrailingBlock`, `AssignStmt` |
| counter.kn:10-12 | `if count > 0 { ... }` in a view | `IfExpr`, `CmpExpr`, D1 |
| todos.kn:3-8 | `type Todo` with default values | `TypeDecl`, `Field` |
| todos.kn:4, 7 | `Id.new()`, `Date.now()` | `PostfixExpr` |
| todos.kn:11 | `stored state todos: List<Todo> = []` + trailing comment | `StateDecl`, `GenericArgs`, `ListLit` |
| todos.kn:13 | `derived left = todos.count { !it.done }` | `DerivedDecl`, `TrailingBlock`, `it`, prefix `!` |
| todos.kn:16 | `Screen(title: ..., subtitle: "{left} left") { ... }` | `ArgList`, `Interp` |
| todos.kn:18 | `TextField(..., text: $draft, grow: 1)` | `Binding` |
| todos.kn:19 | `enabled: !draft.trim().isEmpty` | prefix `!` over a postfix chain |
| todos.kn:22-28 | `if ... { } else { }` | `IfExpr`, D1 |
| todos.kn:25-27 | `List($todos, swipeToDelete: true) { $todo in TodoRow($todo) }` | `ClosureParam` with `$` |
| todos.kn:32-35 | `fn add() { ... }` inside `app` | `Member`, `FnDecl` |
| todos.kn:33 | `todos.append(Todo(title: draft.trim()))` | nested `ArgList` |
| todos.kn:38 | `component TodoRow(bind todo: Todo)` | `ComponentDecl`, `Param` with `bind` |
| todos.kn:41 | `$todo.done` | `Binding` path |
| checkout.kn:3-4 | `use http`, `use money` | `UseDecl` |
| checkout.kn:6-20 | `type` with `List<Id>` and `Money` fields | `TypeDecl` |
| checkout.kn:22-27 | `enum PayStatus` with payload cases | `EnumDecl`, `EnumCase` |
| checkout.kn:29 | `fn pay(...) async -> Receipt ! HttpError` | `FnSig`, D5 |
| checkout.kn:30 | `cart.map(.id)`, `cart.sum(.price)` | `ImplicitMember`, D3 |
| checkout.kn:31 | `try await http.post(..., json: request)` | `PrefixExpr` |
| checkout.kn:32 | `try res.json<Receipt>()` as the result | D2 |
| checkout.kn:35-38 | top-level `let` with a multi-line list and a trailing comma | `LetDecl`, `ListLit`, §3 rule 1 |
| checkout.kn:36 | `Id("kente-01")`, `GHS(250.00)` | ordinary calls (Money syntax is open, docs §17) |
| checkout.kn:40-42 | `app Shop { start Checkout(cart: sampleCart) }` | `StartDecl`, `ScreenTarget` |
| checkout.kn:44 | `screen Checkout(cart: List<Product>)` | `ScreenDecl` |
| checkout.kn:45 | `state status: PayStatus = .idle` | `StateDecl`, `ImplicitMember` |
| checkout.kn:50 | `List(cart) { item in` with the body on the next lines | `TrailingBlock`, `ClosureParams` |
| checkout.kn:66-77 | `match status { ... }` in a view | `MatchExpr`, D1 |
| checkout.kn:67 | `.idle => Button(...) { await submit() }` | `Arm`, `ArmBody` |
| checkout.kn:69-73 | `.paid(receipt) => Column(...) { ... }` over several lines | `Pattern`, `TrailingBlock` |
| checkout.kn:72 | `Button("Done") { back }` | `NavStmt` |
| checkout.kn:74 | `.failed(message) => Banner(message, kind: .error) { ... }` | `Pattern`, `ArgList` |
| checkout.kn:81 | `fn submit() async { ... }` | `FnSig` with no result |
| checkout.kn:83-86 | `await pay(cart) catch e { ...; return }` | `Expr` with `catch`, `ReturnStmt` |
| checkout.kn:84, 87 | `.failed(message: ...)`, `.paid(receipt: receipt)` | `ImplicitMember` + `ArgList` |
| dodge.kn:5 | `stored state best = 0` in `app` + trailing comment | `StateDecl` |
| dodge.kn:6 | `start Menu` | `StartDecl`, D4 |
| dodge.kn:9 | `screen Menu { ... }` with no params | `ScreenDecl` |
| dodge.kn:15 | `{ go Play }` | `NavStmt` |
| dodge.kn:21 | `game Play { ... }` | `GameDecl` |
| dodge.kn:22 | `canvas(width: 360, height: 640, fit: .contain)` | `CanvasDecl` |
| dodge.kn:24 | `Sprite("ship.png", at: (180, 560))` | `Tuple` |
| dodge.kn:29 | `on tick(dt) { ... }` | `OnDecl` |
| dodge.kn:31 | `(ship.x + ...).clamp(20, 340)` | grouping, postfix on `( )`; call rule: Q3 |
| dodge.kn:33 | `if spawn.fire(dt) { ... }` | D1 |
| dodge.kn:34 | `random(20..340)`, `-20` | `RangeExpr`, prefix `-` |
| dodge.kn:37-39 | `for rock in rocks { rock.y += ... }` | `ForStmt`, `AssignStmt` on a member |
| dodge.kn:40 | `rocks.removeWhere { it.y > 680 }` | `TrailingBlock` |
| dodge.kn:42-45 | `if rocks.any { it.hits(ship) } { ... }` | **D1 exception** |
| dodge.kn:44 | `replace GameOver(score: time.floor())` | `NavStmt` |
| dodge.kn:48-53 | game `view` with `Background(...)`, `draw rocks`, `Text(..., at: (16, 16))` | `DrawStmt`, `Tuple` |
| dodge.kn:52 | `"{time.floor()}s"` | `Interp` with a call inside |
| dodge.kn:56 | `screen GameOver(score: Int)` | `ScreenDecl` |
| dodge.kn:57 | `state isRecord = false` + trailing comment with backticks | `StateDecl`, `Comment` |
| dodge.kn:59-62 | `on appear { ... }`; `app.best` read and written | `OnDecl`, `Primary` `app`, `Place` |
| dodge.kn:61 | `if isRecord { app.best = score }` on one line | `IfExpr`, `AssignStmt` |
| dodge.kn:71-72 | `replace Play`, `back` | `NavStmt` |

Constructs from docs/02 that aren't in the examples are covered too: `var`, explicit `let` types, `"""` strings, `?` types, `??`, `?.`, `if let`, multi-pattern arms, generic functions with bounds, `interface`, `entity`, `type X: I`, `use "./file" { ... }`, `theme`, `background { }`, `fail(...)`, `extern module`, `test`, closures with `in`, `back to`, `on: $x.y` labels.

---

## 12. Questions for Kwamina

Each question says what the draft does now, so the grammar is usable either way. Nothing here touches the open questions in docs/02 §17.

### Things the examples need that the docs don't define

**Q1. Missing keywords.** `start` (checkout.kn:41, dodge.kn:6), `bind` (todos.kn:38), `draw` (dodge.kn:50), `canvas` (dodge.kn:22), `to` (`back to Menu`, docs §12) and `module` (`extern module`, docs §14) are used but aren't in the §15 keyword list. The draft treats them as contextual words, so they stay usable as names (`let start = Date.now()` still works). Should any become reserved?

**Q2. Trailing block in a condition (dodge.kn:42).** `if rocks.any { it.hits(ship) } { ... }` needs the D1 exception: two blocks in a row mean "trailing block, then body". Swift bans this and asks for parentheses. Keep the exception, or change the example to `if rocks.any({ it.hits(ship) }) { ... }` and drop it? Keeping it is friendlier to write but harder to explain in an error.

**Q3. The call rule vs `clamp(20, 340)` (dodge.kn:31, also docs §13).** Docs §6 says only the first argument may be positional, "no exceptions". `.clamp(20, 340)` has two. Options: change the example to `.clamp(min: 20, max: 340)`, use a range `.clamp(20..340)`, or allow an exception. The parser accepts it either way; the checker would report it.

**Q4. `canvas(...)` in a `game` (dodge.kn:22).** It's the only call-shaped line among members. Is it a declaration (as in the draft), or should it be `game Play(width: 360, height: 640, fit: .contain)` or `canvas { ... }`? Where does `tick: 120` (docs §13) go?

**Q5. Tuples (dodge.kn:24, 34, 52).** `(180, 560)` is used for positions, but there's no tuple type in docs §1. Are tuples a general feature (`(Int, Int)` types, `.0` access, destructuring), or should `(x, y)` only adapt to an expected `Point`/`Vec2`, the way number literals adapt?

**Q6. Ranges (dodge.kn:34).** Is `20..340` inclusive or exclusive? Is there a second form (`..<` or `..=`)? Are ranges values you can store and loop over (`for i in 0..10`)?

**Q7. One block syntax for three jobs.** `{ ... }` after a call is view children (`Column`), a handler (`Button`), or a closure (`count`). The draft parses them identically and lets the callee's type decide. Fine to keep, or should handlers look different?

**Q8. `match` details.** (a) Does `.paid(receipt)` bind by position or by the case's field label? Can you write `.paid(receipt: r)` to rename? (b) Is there a catch-all (`_`, or `else =>`)? `_` isn't a keyword yet. (c) An arm body is one expression or statement on the line. How do you write a multi-line arm in a handler? `=> { ... }` clashes with closures. (d) Can arms also be separated by commas? (e) Is `for` allowed inside a `view` to repeat children (non-lazy, unlike `List`)?

**Q9. How far `try` and `await` reach.** The draft binds them like `!`: `try a() + b()` covers only `a()`, so `b()` gets an E0302 with a fix-it. Swift's `try` covers everything to its right. Which one?

**Q10. `catch`.** (a) Is the name optional (`catch { return }`)? (b) The draft gives `catch` the lowest precedence, so `let x = a ?? f() catch e { ... }` catches failures of the whole `a ?? f()`. OK? (c) Can the catch block produce a fallback value instead of leaving (`let n = parse(s) catch e { 0 }`)?

**Q11. Multi-line method chains.** Because match arms start with `.` on a new line, a line starting with `.` can't continue the previous line. Chains must break after the dot: `items.\n  filter { ... }`. Swift and Kotlin people expect the dot at the start of the line. Accept the trailing-dot style, or require commas between match arms so a leading dot can continue an expression?

**Q12. Function results.** (a) How do you write a function that returns nothing but can fail? The draft allows `fn save() ! StorageError`. (b) Is `T ! E` allowed only in a function signature (the draft), or anywhere a type goes (`List<Int ! ParseError>`)? (c) The order is `async -> T ! E` (checkout.kn:29). Is `-> T ! E async` an error?

### Things that aren't in the docs yet

**Q13. Methods on types.** The examples call methods on library types (`price.format()`, `ship.hits(...)`), but user `type`s and `entity`s have no way to declare them. `fn` inside a `type` body, or a separate block? And can interfaces require methods (the draft allows `fn` signatures in `interface`)? Can `entity` fields be `let` as well as `var`?

**Q14. Top-level `let`.** checkout.kn:35 has a top-level `let sampleCart`. Docs §16 says no global variables. The draft allows top-level `let` (immutable) but not `var`. Right? Is `let` allowed as a member of a `screen` (a constant per screen)?

**Q15. Function types.** A component that takes a callback (`onSave`) needs a type for it. Suggested: `(Item) -> Bool`, with `async` and `! E` like `FnSig`. Not in the draft yet.

**Q16. Operators and indexing the examples don't show.** The draft assumes `<`, `<=`, `>=`, `==`, `!=`, `%`, `-=`, `*=`, `/=`, `&&`, `||`, and `+` between generic bounds. Confirm `&&`/`||` rather than `and`/`or`. Indexing (`map[key]`, `list[0]`), map literals, `break` and `continue` are all missing; are they in v0, and with what syntax?

**Q17. `on tap` and `dt`.** Docs §8 shows `on tap { ... }`, but not where it goes: a member of a component? Attached to a view? And in `on tick(dt)`, is `dt` a `Float` (dodge.kn uses it as one) or a `Duration` (in the core types list)?

**Q18. Theme entries.** The draft takes `color`, `text` and `radius` entries as shown. Is that the full v0 set (spacing? fonts?), and what words may follow a text size besides `bold`?

### Lexical

**Q19. Strings.** `{` in a string always starts interpolation. How do you write a literal `{`? The draft proposes `\{`, plus `\"`, `\\`, `\n`, `\t`, `\r`, `\u{...}`. Can an interpolation contain another string (`"{name ?? "friend"}"`)? The draft allows it.

**Q20. Non-ASCII identifiers.** The draft allows only ASCII letters, digits and `_` in names. Should Unicode letters be allowed (for example `ɛ` and `ɔ` for Twi names)? It's friendlier for beginners, but it raises confusable-character issues in code review.

**Q21. Comments.** Only `//` so far. Do we want `/* */` block comments, and `///` doc comments for `kente docs` and hover?

### Not grammar, but noticed

- `HttpError`'s message field is `e.userMessage` in checkout.kn:84 but `e.message` in docs/02 §7 and docs/04 §1. Which name is right?
- Docs §12 says `List` keys rows by `id`, and the `$todo in` closure parameter is a binding. Bindings into nested collections are already open in docs §17, so I've left it.
