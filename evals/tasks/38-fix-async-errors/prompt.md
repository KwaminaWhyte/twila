`twila check` fails on my app and I can't see why. Here's what it says:

```
error[E0102]: there's nothing called `http` here

    ┌─ app/screens/daily-quote.twl:25:15
    │
 25 │     let res = http.get("https://api.example.com/quote")
    │               ^^^^ this module isn't imported
    │
help: add `use http`
    │
  1 │ use http
  2 │
    │
    = the app doesn't use daily-quote.twl: if it's left over, delete it
    = more: twila explain E0102

✗ 1 error in 1 file (checked 6 files)
```

What it should do: It loads the quote of the day from the API and shows it with its author. If the request fails it should say "No quote today" instead of spinning forever.

Fix it so it checks and works like that. Don't rewrite the parts that are fine.
