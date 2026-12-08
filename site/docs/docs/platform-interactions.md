---
title: "Search, refresh and input"
description: "Search fields, forms, pull to refresh, swipe actions, context menus, paging and keyboards."
lastUpdated: 1796688000000
prev: {"text":"Tabs and icons","link":"/docs/tabs-icons"}
next: {"text":"Links","link":"/docs/links"}
---

# Search, refresh and input

Search, forms, pull to refresh, swipe actions, context menus, segmented pickers, paging and keyboards are arguments on the views that own them, and each platform draws its own version. They work on Android, iOS and in the web preview.

This excerpt comes from the Payees app in the runtime's fixtures:

<<< @/snippets/payees-controls.twl

## Search

`Screen(search: $query)` adds the platform's search field to the screen and writes what's typed to `query`. It doesn't filter anything by itself: your code decides what to show, for example with a `derived` list that filters on `query`. Tests and `twila drive` call the field `Search`.

## Segments and menus

`Picker(style: .segmented)` shows its options side by side, one selected; the default `.menu` is a button that opens the choices. Both bind `selection:` to one of the `options`. Use segments for two to four short choices.

## Keyboards and hidden text

`TextField(keyboard:)` picks the keyboard: `.text` (the default), `.number`, `.decimal`, `.phone` or `.email`. The bound value is still a `String`: a number keyboard doesn't parse or check it, so convert with `Int.parse` or `Float.parse` and handle the failure, as the [Errors](/docs/errors) sample does.

`secure: true` hides what's typed. It changes how the field looks; it doesn't encrypt or protect the value.

## Forms

A sign-in form needs more than a box to type in. `TextField` takes four more arguments for that:

<<< @/snippets/standalone/forms.twl

- `error:` shows a message under the field in red and turns its border red. A screen reader reads it with the field. Pass `none` when the field is fine.
- `mask:` shapes what's typed. `#` is a digit, `A` a letter, `*` either, and anything else is written as it is. With `mask: "### ### ####"`, typing 0244801122 shows 024 480 1122. Text the app puts in the field is shaped the same way: a number picked from [contacts](/docs/purchases#pick-a-contact), set as 5555648583, shows 555 564 8583. The bound value stays as the app set it.
- `autofill:` tells the phone what the field holds, so it can fill it in: `.name`, `.email`, `.phone`, `.username`, `.password`, `.newPassword`, `.oneTimeCode`, `.address` or `.postalCode`. `.oneTimeCode` takes the code from a text message.
- The return key moves to the next field on the screen, in the order they're written. On the last field it says Done and runs `submit:`. Number pads on iPhone have no return key, so they get a bar above them with Next or Done.
- In a test, `submit("PIN")` presses return on the field named PIN.

Ridge Bank's [sign-in screen](%GITHUB%/blob/main/examples/bank/app/screens/signin.twl) works the same way.

## Scroll sideways and page

`Scroll(.horizontal, paging: true)` scrolls sideways and settles on whole pages. The defaults are vertical, without paging. Put the pages in a `Row` and give each a width, as above.

## Refresh and act on a row

<<< @/snippets/payees-actions.twl

- `refresh:` takes an `async` function. The platform's spinner stays until it returns, so await the real reload inside it.
- When rows arrive above and the person is at the top, as after a refresh, the new rows show. If they've scrolled down, what's on screen stays put. A list with `anchor: .bottom` keeps its [chat behaviour](/docs/lists#keep-a-chat-at-the-bottom).
- To say what a refresh found, call [`toast`](/docs/views#toasts) at the end: "1 new payment".
- `swipeActions:` builds each row's buttons from its item; here Star becomes Unstar once a payee is starred. A button with `style: .destructive` is shown in red.
- `swipeToDelete: true` adds Delete, which removes the item through the binding, so pass the list as `$payees`.

iOS uses its own refresh control and trailing swipe actions. Android uses `SwipeRefreshLayout` and a menu of row actions. The web preview shows equivalent controls.

## Context menus

`menu:` on any view adds the platform's own menu of actions, shown when the person presses and holds the view. Ridge Bank gives each transaction row one:

<<< @/snippets/bank-txn-menu.twl

- The block lists `Button`s, like a view's content. A tap on one runs its handler and closes the menu.
- An `if` can leave a button out: Send again only shows when the other party is a saved payee.
- A button with `style: .destructive` is shown in red, and a disabled one is greyed out.
- The menu doesn't take the place of a tap: the row's `on tap` still opens the receipt.

iOS shows its context menu, Android a popup menu after a long press, and the web preview a popup on right-click or a long press. The menu isn't laid out on the screen, so it doesn't change the view's size.

A menu can go on a whole row, as above, or on a single `Text`. Its buttons can remove the view they belong to: a Delete that takes the item out of the list removes its row too.

## Leave a screen the platform's way

Each platform gives a screen its own ways out, with nothing to write: a back button and edge swipe on iOS, the up arrow and system back on Android, and a drag down or a tap outside for modals and sheets. [Navigation and screens](/docs/navigation#choose-how-a-screen-is-shown) lists them, and [Ask before leaving](/docs/navigation#ask-before-leaving) shows how to guard them.

## Test it

| In a test | With `twila drive` | Does |
| --- | --- | --- |
| `enter("es", into: "Search")` | `type "Search" "es"` | Types into the search field |
| `submit("PIN")` | `submit "PIN"` | Presses return on the field, running its `submit:` |
| `refresh()` | `refresh` | Pulls the list showing down |
| `swipe("Kofi", action: "Star")` | `swipe "Kofi" "Star"` | Taps one of a row's swipe actions |
| `menu("Mobile money", action: "Send again")` | `menu "Mobile money" "Send again"` | Opens the menu of what shows that text and taps one of its buttons |

These run the handlers; they don't reproduce the physical swipe animation, the menu opening or the keyboard a phone shows. After a refresh, `waitFor` the new content. After an action that changes a row's text, use the new text: once Kofi is starred, the row reads `★ Kofi`. Ridge Bank's menu test opens a payment's menu and checks that Send again starts a payment to the same person:

<<< @/snippets/bank-menu-test.twl

If the menu has no button with that label, the call fails and lists the ones it has: `the menu of "Rent" has "Copy", "Delete", not "Share"`. See [Tests](/docs/tests) and [Driving an app](/docs/drive).

The full source of the Payees excerpts is the [Payees fixture](%GITHUB%/blob/main/crates/twila-runtime/fixtures/viewargs.twl).

**Next:** open the app from outside with [Links](/docs/links).
