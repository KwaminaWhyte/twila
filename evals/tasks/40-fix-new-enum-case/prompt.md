`twila check` fails on my app and I can't see why. Here's what it says:

```
error[E0209]: this `match` doesn't handle `.refunded`

    ┌─ app/screens/orders.twl:23:11
    │
 23 │     match s {
    │           ^ 1 case not handled
    │
help: add the missing cases
    │
 26 │       .refunded => fail("not handled yet")
    │
    = more: twila explain E0209

error[E0209]: this `match` doesn't handle `.refunded`

    ┌─ app/orders.twl:15:9
    │
 15 │   match s {
    │         ^ 1 case not handled
    │
help: add the missing cases
    │
 19 │     .refunded => fail("not handled yet")
    │
    = more: twila explain E0209

✗ 2 errors in 2 files (checked 7 files)
```

What it should do: We added a `refunded` case to `OrderStatus` for orders we paid back. Show it as "Refunded" in the list, like the other statuses, and count refunded orders in the "1 refunded" line at the top.

Fix it so it checks and works like that. Don't rewrite the parts that are fine.
