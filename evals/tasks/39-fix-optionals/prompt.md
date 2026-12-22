`twila check` fails on my app and I can't see why. Here's what it says:

```
error[E0206]: `p.nickname` might be `none`

    ┌─ app/screens/greeting.twl:16:22
    │
 16 │           Text("Hi, {p.nickname.uppercase()}")
    │                      ^^^^^^^^^^ check it before calling `.uppercase()`
    │
help: use `?.`
    │
 16 │           Text("Hi, {p.nickname?.uppercase()}")
    │
    = `?.` gives `none` if it's `none`; `if let` checks it first; `?? fallback` gives a value for `none`
    = more: twila explain E0206

error[E0206]: `people.first` might be `none`

    ┌─ app/screens/greeting.twl:18:23
    │
 18 │         Text("First: {people.first.name}")
    │                       ^^^^^^^^^^^^ check it before using `.name`
    │
help: use `?.`
    │
 18 │         Text("First: {people.first?.name}")
    │
    = `?.` gives `none` if it's `none`; `if let` checks it first
    = more: twila explain E0206

✗ 2 errors in 1 file (checked 6 files)
```

What it should do: Each person is greeted by their nickname in capitals, or by their full name when they have no nickname: "Hi, AMA" and "Hi, Kofi Boateng". The last line names the first person: "First: Ama Mensah".

Fix it so it checks and works like that. Don't rewrite the parts that are fine.
