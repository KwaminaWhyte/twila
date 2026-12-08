# Twila grammar (v0)

**Status:** frozen (v0) on 3 Dec 2026. Decisions in §12. A change from here needs an ADR (ADR-013).

**Scope:** every construct used in `examples/*.twl` and in `docs/02-language.md`. Where a decision added something the docs didn't have, docs/02 was updated in the same commit.

**Names:** "Twila", `.twl` and `twila` are placeholders (docs/02 §17).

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
12. [Decisions](#12-decisions)

---

## 1. Notation

W3C-style EBNF, chosen because Twila itself uses `{ }` heavily, so ISO EBNF's `{ }` repetition would be confusing.

| Notation | Meaning |
|---|---|
| `Rule ::= ...` | definition |
| `'text'` | a terminal, exactly as written |
| `A B` | A then B |
| `A \| B` | A or B |
| `A?` `A*` `A+` | optional, zero or more, one or more |
| `( ... )` | grouping |
| `[a-z]` | a character class (lexical rules only) |
| `NL` | a line break that survives the rules in §3 |
| `SAME` | the next token must be on the same line as the previous one |
| `/* ... */` | a comment about the rule |

Rules in §2 work on characters; everything after works on tokens.

---

## 2. Lexical grammar

### 2.1 Source text

Source files are UTF-8, normalized to NFC before lexing.

```ebnf
Whitespace   ::= ( ' ' | '\t' )+                 /* not significant */
LineBreak    ::= '\n' | '\r\n'                   /* becomes NL, see §3 */
Comment      ::= '//' [^/\n] [^\n]* | '//'       /* to end of line; dropped */
DocComment   ::= '///' [^\n]*                    /* kept; attaches to the next item or member */
```

### 2.2 Identifiers and keywords

```ebnf
Ident        ::= IdentStart IdentContinue*       /* but not a ReservedWord or '_' */
IdentStart   ::= XID_Start | '_'                 /* Unicode letters: `ɔdɔ` is a name */
IdentContinue ::= XID_Continue
```

Names that mix scripts or contain confusable characters get a warning (later phase), not an error.

**Reserved words** (docs/02 §15). They can't be names, except as argument labels (§8.3) and member names after `.` (§8.2):

```
app screen component game test type enum entity interface theme fn let var
state stored derived view on use pub extern if else match for in while break
continue return try catch async await background go replace back fail true
false none it self
```

`_` on its own is a token, not a name (§9).

**Contextual words** are ordinary names that mean something special only in one position:

| Word | Special only in | Seen in |
|---|---|---|
| `start` | `StartDecl`, as an `app` member | checkout.twl:41, dodge.twl:6 |
| `bind` | before a parameter name (`Param`) | todos.twl:38 |
| `draw` | `DrawStmt`, at the start of a statement | dodge.twl:50-51 |
| `canvas` | `CanvasDecl`, as a `game` member | dodge.twl:22 |
| `to` | `back to Screen` | docs §12 |
| `module` | `extern module` | docs §14 |
| `color` `text` `radius` `space` | theme entries | docs §12 |
| event names (`appear`, `tick`, `tap`, ...) | after `on` | dodge.twl:29, 59 |

Type names such as `Int`, `String`, `List` are ordinary names. Case matters: `screen` is a keyword, `Screen` is a view.

### 2.3 Literals

```ebnf
IntLit       ::= Digit ( Digit | '_' )*
FloatLit     ::= IntLit '.' Digit ( Digit | '_' )*  /* digit required after '.': `2.abs()` is a call, `20..340` a range */
Digit        ::= [0-9]

ColorLit     ::= '#' Hex Hex Hex Hex Hex Hex ( Hex Hex )?   /* theme entries only */
Hex          ::= [0-9A-Fa-f]

StringLit    ::= '"' StrPart* '"'
StrPart      ::= StrChar | Escape | Interp
StrChar      ::= [^"\\{}\n]
Escape       ::= '\\' ( '"' | '\\' | 'n' | 't' | 'r' | '{' | '}' | 'u{' Hex+ '}' )
Interp       ::= '{' Expr '}'                    /* code mode again: braces nest, strings may nest */

MultiStringLit ::= '"""' LineBreak ( MStrPart | LineBreak )* '"""'
MStrPart     ::= [^"\\{}] | '"' | '""' | Escape | Interp   /* shared indentation is stripped */
```

The lexer emits a string as `StringStart`, then alternating `StringText` and interpolation tokens, then `StringEnd`, keeping a stack of modes so `"{name ?? "friend"}"` works. That keeps the CST lossless and gives interpolated code full error recovery.

### 2.4 Operators and punctuation

Longest match wins.

```
+  -  *  /  %  !  ?  ??  ?.  ..  ..<  =  +=  -=  *=  /=
== !=  <  >  <=  >=  &&  ||  ->  =>  .  ,  :  $  _  (  )  [  ]  {  }
```

---

## 3. Newlines

Twila has no semicolons; a line break ends a statement, member, field, enum case or match arm. The lexer **drops** a line break (it doesn't become `NL`) when:

1. it's inside `( )` or `[ ]`, and not inside a `{ }` opened within them (multi-line argument lists and list literals, checkout.twl:35-38);
2. the last token on the line can't end a statement: a binary or assignment operator (except `<` and `>`, see erratum 1), `,`, `.`, `?.`, `(`, `[`, `{`, `->`, `=>`, `:`, `in`, `!`, `try`, `await`, `catch`;
3. the next token is `else`, `catch`, `}`, `)` or `]`.

Several line breaks in a row become one `NL`. `NL` right after `{` or right before `}` is ignored by every block rule below.

The parser adds one more rule, D7: a line that starts with `.name` or `?.name` continues the expression above it, except directly inside a `match` arm list.

Consequences:

- `a\n- b` is two statements, the second an unused `-b` (a warning, later).
- A call's `(`, a trailing block's `{` and an index's `[` must be on the same line as what comes before them (`SAME`); otherwise they start something new.

---

## 4. Files and items

```ebnf
File         ::= NL? ( Item ( NL Item )* )? NL?

Item         ::= DocComment* 'pub'? ( UseDecl | LetDecl | FnDecl | TypeDecl | EnumDecl
                        | EntityDecl | InterfaceDecl | ExternDecl
                        | AppDecl | ScreenDecl | ComponentDecl | GameDecl
                        | ThemeDecl | TestDecl )

UseDecl      ::= 'use' ( ModulePath | StringLit ImportList? )
ModulePath   ::= Ident ( '.' Ident )*
ImportList   ::= '{' Ident ( ',' Ident )* ','? '}'

LetDecl      ::= 'let' Ident ( ':' Type )? '=' Expr    /* a constant; there's no top-level `var` */

FnDecl       ::= 'fn' Ident GenericParams? ParamList FnSig Block
FnSig        ::= 'async'? ( '->' Type )? ( '!' Type )?  /* always in this order */
ParamList    ::= '(' ( Param ( ',' Param )* ','? )? ')'
Param        ::= 'bind'? Ident ':' Type ( '=' Expr )?
GenericParams ::= '<' GenericParam ( ',' GenericParam )* '>'
GenericParam ::= Ident ( ':' TypePath ( '+' TypePath )* )?

TypeDecl     ::= 'type' Ident GenericParams? Conformance? Body
EntityDecl   ::= 'entity' Ident GenericParams? Conformance? Body
EnumDecl     ::= 'enum' Ident GenericParams? Conformance? Body
Conformance  ::= ':' TypePath ( ',' TypePath )*
Body         ::= '{' NL? ( BodyMember ( NL BodyMember )* )? NL? '}'
BodyMember   ::= DocComment* 'pub'? ( Field | EntityField | EnumCase | FnDecl )
Field        ::= Ident ':' Type ( '=' Expr )?             /* `type` */
EntityField  ::= ( 'var' | 'let' ) Ident ':' Type ( '=' Expr )?   /* `entity` */
EnumCase     ::= Ident ( '(' CaseField ( ',' CaseField )* ','? ')' )?   /* `enum` */
CaseField    ::= Ident ':' Type

InterfaceDecl ::= 'interface' Ident GenericParams? '{' NL? ( InterfaceMember ( NL InterfaceMember )* )? NL? '}'
InterfaceMember ::= Field | 'fn' Ident GenericParams? ParamList FnSig

ExternDecl   ::= 'extern' ( 'module' | 'component' ) Ident '{' NL? ( ExternFn ( NL ExternFn )* )? NL? '}'
ExternFn     ::= 'fn' Ident ParamList FnSig              /* no body */

ThemeDecl    ::= 'theme' '{' NL? ( ThemeEntry ( NL ThemeEntry )* )? NL? '}'
ThemeEntry   ::= ThemeKind Ident '=' ThemeValue
ThemeKind    ::= 'color' | 'text' | 'radius' | 'space'    /* contextual */
ThemeValue   ::= ColorLit ( '/' ColorLit )?               /* light / dark */
               | Number Weight? 'italic'?                 /* `28 bold` */
               | Number
Weight       ::= 'regular' | 'medium' | 'semibold' | 'bold'   /* contextual */
Number       ::= IntLit | FloatLit

TestDecl     ::= 'test' StringLit Block
```

Which body member is allowed where (fields in `type`, `var`/`let` fields in `entity`, cases in `enum`) is checked after parsing, so the error can show the right form. Inside a method, fields are read directly by name, and `self` is the whole value. A `type` method can't assign to fields (E02xx, fix-it: use `.with(...)`).

---

## 5. UI and game declarations

```ebnf
AppDecl      ::= 'app' Ident MemberBlock
ScreenDecl   ::= 'screen' Ident ParamList? ( 'returns' Type )? MemberBlock   /* 'returns': contextual */
ComponentDecl ::= 'component' Ident ParamList? MemberBlock
GameDecl     ::= 'game' Ident ParamList? MemberBlock

MemberBlock  ::= '{' NL? ( Member ( NL Member )* )? NL? '}'

Member       ::= DocComment* ( StateDecl | DerivedDecl | ViewDecl | OnDecl | FnDecl | LetDecl
               | StartDecl                       /* `app` only */
               | CanvasDecl )                    /* `game` only */

StateDecl    ::= 'stored'? 'state' Ident ( ':' Type )? '=' Expr
DerivedDecl  ::= 'derived' Ident ( ':' Type )? '=' Expr
ViewDecl     ::= 'view' Block
OnDecl       ::= 'on' EventName ( '(' Ident ( ',' Ident )* ')' )? Block
EventName    ::= Ident | 'background'            /* `on background` reuses the keyword */
StartDecl    ::= 'start' ScreenTarget
CanvasDecl   ::= 'canvas' SAME ArgList           /* width, height, fit, tick */
```

Placement (`start` only in `app`, `canvas` only in `game`, `on tap` only in `component`, not both `view` and `start` in one `app`) is checked after parsing.

A `view` block uses the ordinary `Block` grammar. Each expression statement in it is one child; `if`, `match` and `for` choose or repeat children; `draw` adds a scene object in a `game`. The checker rejects state changes in a view (E0411).

---

## 6. Types

```ebnf
Type         ::= TypeAtom '?'?
TypeAtom     ::= TypePath GenericArgs?
               | FnType
               | '(' Type ')'                    /* `(fn() -> Int)?` */
FnType       ::= 'fn' '(' ( Type ( ',' Type )* ','? )? ')' FnSig
TypePath     ::= Ident ( '.' Ident )*
GenericArgs  ::= '<' Type ( ',' Type )* '>'
```

`T ! E` appears only in a `FnSig` (declarations and function types), not inside other types. There are no tuple types; `(x, y)` is a `Point` (D6).

---

## 7. Statements

```ebnf
Block        ::= '{' NL? ( Stmt ( NL Stmt )* )? NL? '}'

Stmt         ::= LetStmt | VarStmt | AssignStmt | ForStmt | WhileStmt
               | BreakStmt | ContinueStmt | ReturnStmt | NavStmt | DrawStmt | ExprStmt

LetStmt      ::= 'let' Ident ( ':' Type )? '=' Expr
VarStmt      ::= 'var' Ident ( ':' Type )? '=' Expr
AssignStmt   ::= Place AssignOp Expr
AssignOp     ::= '=' | '+=' | '-=' | '*=' | '/='
Place        ::= ( Ident | 'self' | 'app' ) ( '.' Name | SAME '[' Expr ']' )*

ForStmt      ::= 'for' Ident 'in' CondExpr Block
WhileStmt    ::= 'while' CondExpr Block
BreakStmt    ::= 'break'
ContinueStmt ::= 'continue'
ReturnStmt   ::= 'return' ( SAME Expr )?
NavStmt      ::= 'go' ScreenTarget ( SAME 'as' SAME Expr )?    /* 'as': contextual; a Presentation */
               | 'replace' ScreenTarget
               | 'back' ( SAME 'to' TypePath | SAME 'with' SAME Expr )?   /* 'with': contextual */
ScreenTarget ::= TypePath ( SAME ArgList )?
DrawStmt     ::= 'draw' Expr
ExprStmt     ::= Expr                            /* never starts with '{' */
```

`if` and `match` are expressions (values in `fn` bodies, children in views), so they reach `Stmt` through `ExprStmt`. A statement can't start with `{`: a bare block or closure there would do nothing, and forbidding it is what makes D1 work.

---

## 8. Expressions

### 8.1 Precedence (tightest first)

| Level | Operators | Associativity |
|---|---|---|
| 1 | postfix: `.name`, `?.name`, call `(...)`, generic call `<T>(...)`, index `[...]`, trailing block `{...}` | left |
| 2 | prefix: `!` `-` `try` `await` (each applies to the one operand after it) | right |
| 3 | `*` `/` `%` | left |
| 4 | `+` `-` | left |
| 5 | `..` (includes the end) `..<` (stops before it) | none |
| 6 | `??` | right |
| 7 | `==` `!=` `<` `>` `<=` `>=` | none (no chaining) |
| 8 | `&&` | left |
| 9 | `\|\|` | left |
| 10 | `catch name? { ... }`, applies to everything on its left | none |

### 8.2 Grammar

```ebnf
Expr         ::= OrExpr ( 'catch' Ident? Block )?
OrExpr       ::= AndExpr ( '||' AndExpr )*
AndExpr      ::= CmpExpr ( '&&' CmpExpr )*
CmpExpr      ::= CoalesceExpr ( CmpOp CoalesceExpr )?
CmpOp        ::= '==' | '!=' | '<' | '>' | '<=' | '>='
CoalesceExpr ::= RangeExpr ( '??' CoalesceExpr )?
RangeExpr    ::= AddExpr ( ( '..' | '..<' ) AddExpr )?
AddExpr      ::= MulExpr ( ( '+' | '-' ) MulExpr )*
MulExpr      ::= PrefixExpr ( ( '*' | '/' | '%' ) PrefixExpr )*
PrefixExpr   ::= ( '!' | '-' | 'try' | 'await' )* PostfixExpr
               | 'await' 'go' ScreenTarget ( SAME 'as' SAME Expr )?   /* a screen's result */

PostfixExpr  ::= Primary Postfix*
Postfix      ::= NL? '.' Name                    /* NL? only under D7 */
               | NL? '?.' Name
               | SAME GenericArgs? SAME ArgList  /* generic call only by D2 */
               | SAME '[' Expr ']'
               | SAME TrailingBlock              /* D1 inside conditions */

Primary      ::= Literal
               | Ident | 'it' | 'self' | 'app'
               | ImplicitMember
               | Binding
               | '(' Expr ')'
               | PointLit
               | ListLit | MapLit
               | IfExpr | MatchExpr
               | 'background' SAME Block
               | 'fail' SAME '(' Expr ')'
               | Closure                         /* never at statement start */

Literal      ::= IntLit | FloatLit | StringLit | MultiStringLit | 'true' | 'false' | 'none'
ImplicitMember ::= '.' Name                      /* enum case, theme token, argument value or key path: D3 */
Binding      ::= '$' Ident ( '.' Name )*
PointLit     ::= '(' Expr ',' Expr ')'           /* D6 */
ListLit      ::= '[' ( Expr ( ',' Expr )* ','? )? ']'
MapLit       ::= '[' ':' ']'
               | '[' MapEntry ( ',' MapEntry )* ','? ']'
MapEntry     ::= Expr ':' Expr
Name         ::= Ident | ReservedWord            /* after '.', any word is a member name */
```

A `catch` block either leaves (`return`, `back`, `fail`, `break`, `continue`) or ends with a fallback value of the success type: `let n = Int.parse(text) catch { 0 }`.

### 8.3 Calls, arguments and trailing blocks

```ebnf
ArgList      ::= '(' ( Arg ( ',' Arg )* ','? )? ')'
Arg          ::= ( Label ':' )? Expr
Label        ::= Ident | ReservedWord            /* `on: $settings.notify` */

TrailingBlock ::= '{' ( ClosureParams 'in' )? NL? ( Stmt ( NL Stmt )* )? NL? '}'
Closure      ::= TrailingBlock
ClosureParams ::= ClosureParam ( ',' ClosureParam )*
ClosureParam ::= Ident | '$' Ident
```

The parser accepts any mix of positional and labelled arguments; the **call rule** (only the first argument may be positional, docs §6) is checked afterwards so the error can offer a fix-it.

A trailing block is parsed the same way whether it becomes view children (`Column`), a handler (`Button`) or a closure (`todos.count`). The callee's type decides which.

To tell `{ item in ... }` from a block, the parser looks ahead from `{` for `ClosureParams 'in'`. No statement can start with `name in` or `name, name`, so this never misreads a block.

### 8.4 `if` and `match`

```ebnf
IfExpr       ::= 'if' Condition Block ( 'else' ( IfExpr | Block ) )?
Condition    ::= 'let' Ident '=' CondExpr | CondExpr
CondExpr     ::= Expr                            /* parsed under D1 */

MatchExpr    ::= 'match' CondExpr '{' NL? ( Arm ( NL Arm )* )? NL? '}'
Arm          ::= Pattern ( ',' Pattern )* '=>' ArmBody
ArmBody      ::= Block                           /* several lines; never a closure */
               | Expr | AssignStmt | NavStmt | ReturnStmt | BreakStmt | ContinueStmt | DrawStmt
```

Arms are separated by line breaks only.

---

## 9. Patterns

```ebnf
Pattern      ::= '.' Name ( '(' SubPattern ( ',' SubPattern )* ','? ')' )?
               | Literal
               | '_'                             /* everything not matched yet */
SubPattern   ::= ( Name ':' )? ( Ident | '_' )   /* by position, or by label: `.failed(message: m)` */
```

---

## 10. Disambiguation rules

**D1. Blocks after a condition.** In `if`, `while`, `for ... in` and `match` heads, a `{` starts the body, not a trailing block. Exception: if that `{ ... }` is followed on the same line by another `{`, the first is a trailing block on the condition's last call or member, and the second is the body.

```twl
if todos.isEmpty { ... } else { ... }     // body: todos.twl:22
if rocks.any { it.hits(ship) } { ... }    // trailing block, then body: dodge.twl:42
```

The parser finds the matching `}` by counting braces in the token stream (strings are already single tokens), then looks at the next token. No backtracking. It never misreads a valid program, because a statement can't start with `{`. If the trailing-block reading leaves no body, the error says so and suggests adding one.

**D2. `<` after a name.** After `Name` in an expression, `<` starts generic arguments only if `< Type (, Type)* >` parses and is followed directly (`SAME`) by `(`. Otherwise it's less-than. Comparisons don't chain, so the only inputs this could misread were already invalid.

**D3. `.name` with no receiver.** `ImplicitMember` covers enum cases (`.idle`), theme tokens (`.title`), argument values (`.center`) and key paths (`.price` in `cart.sum(.price)`). One node; the type checker decides from the expected type.

**D4. Statements that start with a word.** `start`, `draw`, `go`, `replace` and `back` begin a statement only where §5/§7 allow it. `back` alone pops; `back to Menu` pops to a screen.

**D5. `!` in two roles.** In expressions `!` is prefix "not". In `FnSig` it separates the result from the error type. Position decides.

**D6. Points and parentheses.** `(e)` is grouping. `(e, e)` is a `Point` literal: both parts adapt to `Float` the way number literals do. Three or more elements, or one with a trailing comma, is an error that explains there are no tuples and suggests a `type`.

**D7. Leading-dot chains.** When the next line starts with `.name` or `?.name`, the parser skips the `NL` and continues the expression above, so chains can be written like Swift and Kotlin:

```twl
let names = users
  .filter { it.active }
  .map(.name)
```

Not inside a `match` arm list: there a line starting with `.` is the next arm. Not in the head of an `if`, `while`, `for` or `match` either, so a missing `{` there can't turn the next line into part of the condition. To continue a chain in an arm, use a block arm. Like in Swift, a line that is only `.case` after another statement continues it; write `return .idle` instead. The formatter puts chain breaks before the dot.

---

## 11. Coverage of the examples

Every line of the four examples that uses a construct, and the rule that covers it.

| Where | Construct | Rule |
|---|---|---|
| counter.twl:1 | line comment | `Comment` |
| counter.twl:3 | `app Counter { ... }` | `AppDecl` |
| counter.twl:4 | `state count = 0` | `StateDecl` |
| counter.twl:6 | `view { ... }` | `ViewDecl` |
| counter.twl:7 | `Column(gap: 16, align: .center) { ... }` | `ArgList`, `ImplicitMember`, `TrailingBlock` |
| counter.twl:8 | `"Tapped {count} times"` | `StringLit`, `Interp` |
| counter.twl:9 | `Button("Tap me") { count += 1 }` | `TrailingBlock`, `AssignStmt` |
| counter.twl:10-12 | `if count > 0 { ... }` in a view | `IfExpr`, `CmpExpr`, D1 |
| todos.twl:3-8 | `type Todo` with default values | `TypeDecl`, `Field` |
| todos.twl:4, 7 | `Id.new()`, `Date.now()` | `PostfixExpr` |
| todos.twl:11 | `stored state todos: List<Todo> = []` + trailing comment | `StateDecl`, `GenericArgs`, `ListLit` |
| todos.twl:13 | `derived left = todos.count { !it.done }` | `DerivedDecl`, `TrailingBlock`, `it`, prefix `!` |
| todos.twl:16 | `Screen(title: ..., subtitle: "{left} left") { ... }` | `ArgList`, `Interp` |
| todos.twl:18 | `TextField(..., text: $draft, grow: 1)` | `Binding` |
| todos.twl:19 | `enabled: !draft.trim().isEmpty` | prefix `!` over a postfix chain |
| todos.twl:22-28 | `if ... { } else { }` | `IfExpr`, D1 |
| todos.twl:25-27 | `List($todos, swipeToDelete: true) { $todo in TodoRow($todo) }` | `ClosureParam` with `$` |
| todos.twl:32-35 | `fn add() { ... }` inside `app` | `Member`, `FnDecl` |
| todos.twl:33 | `todos.append(Todo(title: draft.trim()))` | nested `ArgList` |
| todos.twl:38 | `component TodoRow(bind todo: Todo)` | `ComponentDecl`, `Param` with `bind` |
| todos.twl:41 | `$todo.done` | `Binding` path |
| checkout.twl:3-4 | `use http`, `use money` | `UseDecl` |
| checkout.twl:6-20 | `type` with `List<Id>` and `Money` fields | `TypeDecl` |
| checkout.twl:22-27 | `enum PayStatus` with payload cases | `EnumDecl`, `EnumCase` |
| checkout.twl:29 | `fn pay(...) async -> Receipt ! HttpError` | `FnSig`, D5 |
| checkout.twl:30 | `cart.map(.id)`, `cart.sum(.price)` | `ImplicitMember`, D3 |
| checkout.twl:31 | `try await http.post(..., json: request)` | `PrefixExpr` |
| checkout.twl:32 | `try res.json<Receipt>()` as the result | D2 |
| checkout.twl:35-38 | top-level `let` with a multi-line list and a trailing comma | `LetDecl`, `ListLit`, §3 rule 1 |
| checkout.twl:36 | `Id("twila-01")`, `GHS(250.00)` | ordinary calls (Money syntax is open, docs §17) |
| checkout.twl:40-42 | `app Shop { start Checkout(cart: sampleCart) }` | `StartDecl`, `ScreenTarget` |
| checkout.twl:44 | `screen Checkout(cart: List<Product>)` | `ScreenDecl` |
| checkout.twl:45 | `state status: PayStatus = .idle` | `StateDecl`, `ImplicitMember` |
| checkout.twl:50 | `List(cart) { item in` with the body on the next lines | `TrailingBlock`, `ClosureParams` |
| checkout.twl:66-77 | `match status { ... }` in a view | `MatchExpr`, D1, D7 exception |
| checkout.twl:67 | `.idle => Button(...) { await submit() }` | `Arm`, `ArmBody` |
| checkout.twl:69-73 | `.paid(receipt) => Column(...) { ... }` over several lines | `Pattern`, `TrailingBlock` |
| checkout.twl:72 | `Button("Done") { back }` | `NavStmt` |
| checkout.twl:74 | `.failed(message) => Banner(message, kind: .error) { ... }` | `Pattern`, `ArgList` |
| checkout.twl:81 | `fn submit() async { ... }` | `FnSig` with no result |
| checkout.twl:83-86 | `await pay(cart) catch e { ...; return }` | `Expr` with `catch`, `ReturnStmt` |
| checkout.twl:84, 87 | `.failed(message: e.message)`, `.paid(receipt: receipt)` | `ImplicitMember` + `ArgList` |
| dodge.twl:5 | `stored state best = 0` in `app` + trailing comment | `StateDecl` |
| dodge.twl:6 | `start Menu` | `StartDecl`, D4 |
| dodge.twl:9 | `screen Menu { ... }` with no params | `ScreenDecl` |
| dodge.twl:15 | `{ go Play }` | `NavStmt` |
| dodge.twl:21 | `game Play { ... }` | `GameDecl` |
| dodge.twl:22 | `canvas(width: 360, height: 640, fit: .contain)` | `CanvasDecl` |
| dodge.twl:24 | `Sprite("ship.png", at: (180, 560))` | `PointLit`, D6 |
| dodge.twl:29 | `on tick(dt) { ... }` | `OnDecl` |
| dodge.twl:31 | `(ship.x + ...).clamp(20..340)` | grouping, postfix on `( )`, `RangeExpr` |
| dodge.twl:33 | `if spawn.fire(dt) { ... }` | D1 |
| dodge.twl:34 | `(random(20..340), -20)` | `PointLit`, `RangeExpr`, prefix `-` |
| dodge.twl:37-39 | `for rock in rocks { rock.y += ... }` | `ForStmt`, `AssignStmt` on a member |
| dodge.twl:40 | `rocks.removeWhere { it.y > 680 }` | `TrailingBlock` |
| dodge.twl:42-45 | `if rocks.any { it.hits(ship) } { ... }` | **D1 exception** |
| dodge.twl:44 | `replace GameOver(score: time.floor())` | `NavStmt` |
| dodge.twl:48-53 | game `view` with `Background(...)`, `draw rocks`, `Text(..., at: (16, 16))` | `DrawStmt`, `PointLit` |
| dodge.twl:52 | `"{time.floor()}s"` | `Interp` with a call inside |
| dodge.twl:56 | `screen GameOver(score: Int)` | `ScreenDecl` |
| dodge.twl:57 | `state isRecord = false` + trailing comment with backticks | `StateDecl`, `Comment` |
| dodge.twl:59-62 | `on appear { ... }`; `app.best` read and written | `OnDecl`, `Primary` `app`, `Place` |
| dodge.twl:61 | `if isRecord { app.best = score }` on one line | `IfExpr`, `AssignStmt` |
| dodge.twl:71-72 | `replace Play`, `back` | `NavStmt` |

Constructs from docs/02 that aren't in the examples are covered too: `var`, explicit `let` types, `"""` strings, `?` types, `??`, `?.`, `if let`, multi-pattern and block arms, `_`, generic functions with bounds, `interface`, `entity`, methods in `type`, `type X: I`, `use "./file" { ... }`, `theme`, `background { }`, `fail(...)`, `extern module`, `test`, closures with `in`, function types, `back to`, `on: $x.y` labels, map literals, indexing, `break`, `continue`, leading-dot chains.

---

## 12. Decisions

Made on 3 Dec 2026 after the first review. Each one is reflected in the rules above and in docs/02.

| # | Question | Decision |
|---|---|---|
| Q1 | `start`, `bind`, `draw`, `canvas`, `to`, `module` aren't keywords | Contextual words, listed in docs/02 §15. They stay usable as names. |
| Q2 | `if rocks.any { ... } {` (dodge.twl:42) | Keep it, via D1. Deterministic, never misreads a valid program, and it's what people write. |
| Q3 | `.clamp(20, 340)` breaks the call rule | The example changed to `.clamp(20..340)`. The call rule stays exception-free. |
| Q4 | `canvas(...)` in a `game` | Stays a member declaration. `tick: 120` is one of its arguments. |
| Q5 | tuples | No general tuples. `(x, y)` is a `Point` literal (D6); `Point` is a core type. |
| Q6 | ranges | `a..b` includes `b`, `a..<b` stops before it (as in Kotlin). Ranges are `Range<T>` values you can store and loop over. |
| Q7 | one `{ }` syntax for children, handlers and closures | Kept. The callee's type decides. |
| Q8 | `match` details | Payloads bind by position, or by label (`.failed(message: m)`). `_` is the catch-all. `=> { ... }` is a multi-line block arm. Arms are separated by line breaks only. `for` may repeat children in a `view`. |
| Q9 | how far `try` / `await` reach | One operand, like `!`. Each fallible call is marked where it happens: `try a() + try b()`. |
| Q10 | `catch` | The name is optional. Lowest precedence. The block may end with a fallback value. |
| Q11 | multi-line chains | Leading dot continues the line above (D7), except inside a match arm list. |
| Q12 | function results | `fn save() ! StorageError` is allowed. `T ! E` only in signatures and function types. The order is fixed: `async -> T ! E`. |
| Q13 | methods | `fn` inside `type`, `entity` and `enum` bodies. A `type`'s methods can't change fields; an `entity`'s can. Interfaces can require methods. Entity fields can be `let` or `var`. |
| Q14 | top-level `let` | Allowed (constants only; no top-level `var`). `let` is allowed as a member of `app`, `screen`, `component` and `game`. |
| Q15 | function types | `fn(Todo) -> Bool`, `fn()`, `fn(Id) async -> User ! HttpError`. Reusing `fn` means no `Void` type is needed. |
| Q16 | operators, indexing, loops | `&& \|\| !`, `% == != < <= >=`, `-= *= /=`. `list[i]` traps outside the list (a bug, like overflow); `list.get(i)` and `map[key]` give optionals. Map literals `["a": 1]`, empty `[:]`. `break` and `continue` are keywords. |
| Q17 | `on tap`, `dt` | `on tap` is a `component` member and makes the whole component tappable. `dt` is seconds as a `Float`. |
| Q18 | theme entries | `color`, `text` (size, optional weight `regular`/`medium`/`semibold`/`bold`, optional `italic`), `radius`, `space`. |
| Q19 | strings | `\{` and `\}` for literal braces, plus `\" \\ \n \t \r \u{...}`. Interpolations may contain strings. |
| Q20 | Unicode names | Allowed (Unicode XID rules, NFC). Mixed-script and confusable names get a warning later. |
| Q21 | comments | `//` and `///` doc comments. No block comments (one way to do it). |
| - | `e.userMessage` vs `e.message` | `e.message` everywhere; checkout.twl:84 changed. |

### Errata (found while building the parser)

These keep the frozen grammar's intent and every example unchanged; they fix cases the text got wrong.

1. **§3 rule 2:** `<` and `>` at the end of a line don't continue it, because `>` also closes type arguments: `items: List<Id>` (checkout.twl:13) is a complete line.
2. **D7:** leading-dot chains don't apply in the head of an `if`, `while`, `for` or `match`, so a missing `{` there can't swallow the next line (`match status` followed by `.idle => ...`).
3. **docs/05 §4:** the test example used `let app = ...`, but `app` is a keyword. It now uses `let shop = ...`.

Still open, on purpose: the six questions in docs/02 §17 (name, Int overflow, localization syntax, bindings into nested collections, `Money` literals, minimum OS).
