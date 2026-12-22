`twila check` fails on my app and I can't see why. Here's what it says:

```
error[E0602]: an import names its file without `.twl`

   ┌─ app/screens/menu.twl:1:5
   │
 1 │ use "./about.twl" { AboutPage }
   │     ^^^^^^^^^^^^^ Twila adds `.twl` itself, so this looks for `./about.twl.twl`
   │
help: leave off `.twl`
   │
 1 │ use "./about" { AboutPage }
   │
   = more: twila explain E0602

error[E0602]: there's no file called `../versions.twl`

   ┌─ app/screens/menu.twl:2:5
   │
 2 │ use "../versions" { AppVersion }
   │     ^^^^^^^^^^^^^ Twila looked for `../versions.twl` in this file's folder
   │
help: use `../version`
   │
 2 │ use "../version" { AppVersion }
   │
   = more: twila explain E0602

error[E0106]: there's no screen called `AboutPage`

   ┌─ app/screens/menu.twl:9:30
   │
 9 │         Button("About") { go AboutPage() }
   │                              ^^^^^^^^^ not declared anywhere
   │
   = the screens are `Menu`
   = the app doesn't use menu.twl: if it's left over, delete it
   = more: twila explain E0106

✗ 3 errors in 1 file (checked 8 files)
```

What it should do: The menu shows "Version 1.2.0" from `AppVersion`, and its "About" button opens the about page, which says "Made with care in Accra".

Fix it so it checks and works like that. Don't rewrite the parts that are fine.
