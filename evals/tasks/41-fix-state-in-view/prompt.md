`twila check` fails on my app and I can't see why. Here's what it says:

```
error[E0401]: this needs a binding, so it can change `name`

   ┌─ app/screens/name-tag.twl:8:38
   │
 8 │         TextField("Your name", text: name)
   │                                      ^^^^ write `$name` to pass a binding
   │
help: use `$name`
   │
 8 │         TextField("Your name", text: $name)
   │
   = more: twila explain E0401

error[E0411]: views can't change state while drawing

    ┌─ app/screens/name-tag.twl:10:11
    │
 10 │           greeting = "Hello, stranger"
    │           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ this would run every time the screen redraws, and loop forever
    │
    = change state in an event instead: a button's `{ }`, or `on appear { }`
    = more: twila explain E0411

error[E0411]: views can't change state while drawing

    ┌─ app/screens/name-tag.twl:12:11
    │
 12 │           greeting = "Hello, {name}"
    │           ^^^^^^^^^^^^^^^^^^^^^^^^^^ this would run every time the screen redraws, and loop forever
    │
    = change state in an event instead: a button's `{ }`, or `on appear { }`
    = more: twila explain E0411

✗ 3 errors in 1 file (checked 6 files)
```

What it should do: As you type your name, the big line says "Hello, Ama"; with the field empty it says "Hello, stranger".

Fix it so it checks and works like that. Don't rewrite the parts that are fine.
