`twila check` fails on my app and I can't see why. Here's what it says:

```
error[E0602]: there's no file called `./about.twl.twl`

   ┌─ app/screens/menu.twl:1:5
   │
 1 │ use "./about.twl" { AboutPage }
   │     ^^^^^^^^^^^^^ Twila looked for `./about.twl.twl` in this file's folder
   │
   = more: twila explain E0602

error[E0602]: there's no file called `../versions.twl`

   ┌─ app/screens/menu.twl:2:5
   │
 2 │ use "../versions" { AppVersion }
   │     ^^^^^^^^^^^^^ Twila looked for `../versions.twl` in this file's folder
   │
   = more: twila explain E0602

error[E0106]: there's no screen called `AboutPage`

   ┌─ app/screens/menu.twl:9:30
   │
 9 │         Button("About") { go AboutPage() }
   │                              ^^^^^^^^^ not declared anywhere
   │
   = the screens are `Menu`
   = more: twila explain E0106

✗ 3 errors in 1 file (checked 8 files)
```

What it should do: The menu shows "Version 1.2.0" from `AppVersion`, and its "About" button opens the about page, which says "Made with care in Accra".

Fix it so it checks and works like that. Don't rewrite the parts that are fine.
