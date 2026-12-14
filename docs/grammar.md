# Tol Grammar

This is the grammar the parser implements. Whitespace is significant:
indentation starts and ends blocks, and a line that completes a statement
gets an inferred `;` (shown explicitly below).

Every `tol` code block in this document is checked by
`crates/tolc/tests/grammar.rs`: plain `tol` blocks must parse, and
`tol,error` blocks must fail.

```ebnf
program     = { statement } ;
statement   = let | function | class | if | while | foreach
            | import | return | break | continue | expr_stmt ;

let         = "ang" IDENT "=" expression ";" ;
function    = "paraan" IDENT "(" [ params ] ")" ":" block ;
params      = param { "," param } [ "," ] ;
param       = IDENT ;
class       = "klase" IDENT [ ":" INDENT { function } DEDENT | ";" ] ;

if          = "kung" expression ":" block
              { "kundi" expression ":" block }
              [ "kungwala" ":" block ] ;
while       = "habang" expression ":" block ;
foreach     = "bawat" IDENT "sa" expression ":" block ;

import      = "kunin" import_segment { "/" import_segment } ";" ;
import_segment = IDENT | ".." ;
return      = "ibalik" [ expression ] ";" ;
break       = "biyakin" ";" ;
continue    = "ituloy" ";" ;
expr_stmt   = expression ";" ;
block       = INDENT { statement } DEDENT ;

expression  = assignment ;
assignment  = logic_or [ assign_op assignment ] ;
assign_op   = "=" | "+=" | "-=" | "*=" | "/=" | "%=" ;
logic_or    = logic_and { "o" logic_and } ;
logic_and   = equality { "at" equality } ;
equality    = comparison { ( "==" | "!=" ) comparison } ;
comparison  = range { ( "<" | "<=" | ">" | ">=" ) range } ;
range       = term [ ( ".." | "..=" ) term ] ;
term        = factor { ( "+" | "-" ) factor } ;
factor      = unary { ( "*" | "/" | "%" ) unary } ;
unary       = ( "di" | "-" ) unary | postfix ;
postfix     = primary { call | field | index } ;
call        = "(" [ arguments ] ")" ;
arguments   = expression { "," expression } [ "," ] ;
field       = "." IDENT ;
index       = "[" expression "]" ;

primary     = INT | FLOAT | STRING | "totoo" | "mali" | IDENT | "sarili"
            | "(" expression ")" | lambda | list | list_init ;
lambda      = "|" [ params ] "|" expression ;
list        = "[" [ arguments ] "]" ;
list_init   = "@" "[" expression ";" expression "]" ;
```

## Statements

```tol
ang x = 1
```

```tol
paraan idagdag(a, b):
    ibalik a + b
```

```tol
klase Tao:
    paraan bago(pangalan):
        sarili.pangalan = pangalan

    paraan bati():
        ibalik sarili.pangalan
```

```tol
klase WalangLaman
```

```tol
kung x > 0:
    ang y = 1
kundi x < 0:
    ang y = 2
kungwala:
    ang y = 3
```

```tol
habang totoo:
    biyakin
```

```tol
bawat n sa 0..=5:
    ituloy
```

```tol
kunin my_lib
kunin lib/utils
kunin ../shared
kunin file
```

`kunin` takes identifier paths. A single-segment name that matches a stdlib
module (`io`, `file`, `oras`, `sistema`, `math`, `teksto`) imports the stdlib;
anything else is a path relative to the current file. `isulat`, `isulatln`, and `input` are in the prelude.

```tol,error
kunin /io
```

## Expressions

```tol
ang f = |x, y| x + y
ang xs = [1, 2, 3,]
ang ys = @[0; 10]
ang r = (0..=6).hakbang(2)
x = 1
x += 1
ang unang = xs[0]
ang haba = xs.haba()
```

## Errors

A declaration needs a name and a value.

```tol,error
ang = 1
```

```tol,error
ang x =
```

A block opener needs a `:` and an indented block.

```tol,error
kung totoo
```

Only methods are allowed inside a class body.

```tol,error
klase Tao:
    ang x = 1
```
