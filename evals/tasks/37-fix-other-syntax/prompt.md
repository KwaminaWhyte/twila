`twila check` fails on my app and I can't see why. Here's what it says:

```
error[E0123]: Twila doesn't use semicolons

   ┌─ app/screens/counter.twl:2:18
   │
 2 │   state count = 0;
   │                  ^ a line break ends a statement
   │
help: remove the `;`
   │
 2 │   state count = 0
   │
   = more: twila explain E0123

error[E0134]: Twila has no `? :`

   ┌─ app/screens/counter.twl:7:24
   │
 7 │         Text(count > 0 ? "Tapped {count} times" : "Not tapped yet")
   │                        ^ this asks a question in another language's way
   │
help: write it as an `if`
   │
 7 │         Text(if count > 0 { "Tapped {count} times" } else { "Not tapped yet" })
   │
   = `if` gives a value: `if count > 0 { "some" } else { "none" }`
   = more: twila explain E0134

error[E0134]: Twila has no `++`

   ┌─ app/screens/counter.twl:8:39
   │
 8 │         Button("Tap", onClick: { count++ })
   │                                       ^^ write `+= 1`
   │
help: use `+= 1`
   │
 8 │         Button("Tap", onClick: { count += 1 })
   │
   = more: twila explain E0134

error[E0123]: Twila doesn't use semicolons

    ┌─ app/screens/counter.twl:9:36
    │
  9 │         Button("Reset") { count = 0; print("reset") }
    │                                    ^ a line break ends a statement
    │
help: put the next statement on its own line
    │
  9 │         Button("Reset") { count = 0
 10 │         print("reset") }
    │
    = more: twila explain E0123

✗ 4 errors in 1 file (checked 6 files)
```

What it should do: It's a counter: "Not tapped yet" at first, "Tapped 2 times" after two taps on "Tap", and "Reset" sets it back.

Fix it so it checks and works like that. Don't rewrite the parts that are fine.
