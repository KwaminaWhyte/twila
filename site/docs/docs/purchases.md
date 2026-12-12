---
title: "In-app purchases, contacts and calendar"
description: "Sell subscriptions and products with Store.buy, hear late purchases in on purchase, pick a contact's number and add an event to the calendar, all testable without a store account."
lastUpdated: 1796688000000
prev: {"text":"Widgets and Live Activities","link":"/docs/widgets"}
next: {"text":"Card payments and the in-app browser","link":"/docs/payments"}
---

# In-app purchases, contacts and calendar

`Store`, `Contacts` and `Calendar` are built-in modules: call them from a handler, with no import and no native code of your own (ADR-036). The phone answers each call. Tests, `twila drive`, headless runs and the web preview stand in for it, so a test of "subscribe", "pick a recipient" or "remind me" never needs a store account, a contact or a calendar.

The stores only allow `Store` for digital goods: subscriptions, levels, features. For real-world goods and services, such as data bundles, tickets or deliveries, take cards with [Card payments and the in-app browser](/docs/payments).

| Call | Gives |
| --- | --- |
| `await Store.products(ids)` | The products with these ids that the store sells, priced in the person's money |
| `await Store.buy(product)` | A `Purchase`: did it go through, wait, get cancelled or fail |
| `await Store.entitlements()` | What the person owns now, as `Transaction`s |
| `await Store.restore()` | The same, after asking the store again, for a Restore purchases button |
| `on purchase(t)` | On the `app`: a purchase that completed outside `Store.buy` |
| `await Contacts.pick()` | The phone's contact picker: a `Contact` (`name`, `phone`), or `none` |
| `await Calendar.add(title, starts:, ...)` | The phone's new-event editor, filled in: `true` when saved |

iOS uses StoreKit 2, and Android uses Google Play Billing. None of these asks for a permission.

## Sell in the app

Products are set up in App Store Connect and the Play Console. The app only names their ids, in code, not in twila.toml. An app that sells different products per environment can read them from [`env`](/docs/environments).

1. `Store.products(ids)` gives a `Product` for each id the store knows. Ids it doesn't know are left out, so an empty list means nothing is on sale.
2. `Store.buy(product)` shows the store's sheet. The person confirms and pays there.
3. The `Purchase` it gives says how that went. On `.purchased`, unlock what they bought and send the receipt to your server.

| `Product` field | Is |
| --- | --- |
| `id` | The id from the store's console |
| `title`, `description` | As the store lists them |
| `price` | The price as the store shows it, in the person's money: `"GH₵25.00"` |
| `period` | How often a subscription renews: `"week"`, `"month"` or `"year"`. `none` for a product bought once |

| `Purchase.status` | Means | What to do |
| --- | --- | --- |
| `.purchased` | It went through; `transaction` holds it | Unlock it, and send `transaction.receipt` to the server |
| `.pending` | Waiting on someone else: a parent's approval (Ask to Buy) or a payment that clears later | Say so. If it goes through, the app's `on purchase(t)` runs |
| `.cancelled` | The person closed the store's sheet | Nothing |
| `.failed` | The store couldn't take it; `error` says why, in words for a person | Show the error. Nothing was charged |

`Purchase` is a record with a status, so `match r.status` handles every case, as with `PermissionStatus`.

## A whole example

A cookbook sells a yearly Pro subscription. It asks the store at launch whether the person has Pro, buys it from a button, restores it, and hears a purchase a parent approves later. Each receipt goes to the app's server:

<<< @/snippets/standalone/cookbook/cookbook.twl

Its tests price the product and answer the receipt from `cookbook.mocks.json` beside it:

<<< @/snippets/standalone/cookbook/cookbook.mocks.json

Without the `store.products` mock, the stand-in sells any id at `"$0.99"`, with the id as its title.

## What the person owns

`Store.entitlements()` is what the person owns now: products bought once, and subscriptions that haven't run out. Ask at launch, so Pro is still on after a reinstall or on a new phone with the same account. `Store.restore()` asks the store again first. Offer it as a Restore purchases button; App Review expects one in apps that sell subscriptions.

A `Transaction` has:

| Field | Is |
| --- | --- |
| `id` | The store's id for it |
| `product` | The product's id |
| `at` | When it was bought, a `Date` |
| `expires` | When a subscription runs out. `none` for a product bought once, and always `none` on Android, where only your server can ask Google |
| `receipt` | Proof for your server: the signed transaction (a JWS) from Apple, the purchase token from Google |
| `store` | `"appStore"`, `"googlePlay"`, or `"test"` where the runtime stands in |

## Purchases that complete later

`on purchase(t)` on the `app` runs for a `Transaction` that completed outside `Store.buy`: a parent approved it, a payment cleared, a subscription renewed, the person bought it on another phone, or the app closed before it finished last time. It doesn't run for a purchase `buy` already answered. Screens don't declare it.

The phone can hand over an unfinished purchase as the app starts. Twila keeps it until the app is running, then runs `on purchase(t)`.

## Your server checks the receipt

Twila doesn't check receipts on the phone. Send `t.receipt` to your server with [`http`](/docs/http-json), and let the server check it with Apple or Google before it trusts the purchase. Once the app has a transaction, Twila finishes it on iOS and acknowledges it on Android, so Google Play doesn't refund it after three days.

Products bought again and again (consumables, such as coins) aren't covered yet.

## Ridge Bank's Premium

Ridge Premium is a monthly subscription that unlocks the monthly statement on the Profile tab. The app names its id:

<<< @/snippets/bank-premium-id.twl

At launch the app asks the store whether the person has it: `premium = (await Store.entitlements()).any { it.product == premiumId }`. A purchase approved later turns it on too:

<<< @/snippets/bank-on-purchase.twl

The offer on Profile shows the price as the store gives it, or says Premium isn't on sale when the store doesn't know the id:

<<< @/snippets/bank-premium-offer.twl

Subscribe handles each outcome, and Restore purchases looks for Premium among what the person owns:

<<< @/snippets/bank-premium-buy.twl

Each receipt goes to the bank's server with `queue: true`, so it's sent later if the phone is offline:

<<< @/snippets/bank-premium-receipt.twl

`mocks/bank.json` prices Premium for tests and the web preview:

<<< @/snippets/bank-premium-mocks.json

## Pick a contact

`await Contacts.pick()` shows the phone's own contact picker. The person picks someone's phone number, and the app gets a `Contact` with `name` and the `phone` picked, written as the address book has it. It gives `none` when they close the picker.

The system shows the picker, not the app, and the app sees only the number picked. So it needs no permission and no `contacts` reason in twila.toml. Reading the whole address book isn't supported; it would need a permission and a privacy review.

Ridge Bank's Send screen offers it under the number field:

<<< @/snippets/bank-contacts-button.twl

A picked number such as `+233 24 498 7654` becomes a local one:

<<< @/snippets/bank-contacts-pick.twl

The field's `mask:` shapes what the app puts in it, as it shapes what's typed. On the iOS simulator, picking Kate Bell's mobile, `(555) 564-8583`, shows `555 564 8583`. The bound value is still the text the app set. See [Forms](/docs/platform-interactions#forms).

## Add to the calendar

`await Calendar.add(title, starts:, ends:, allDay:, notes:)` opens the phone's new-event editor, filled in. The person picks the calendar and saves. It gives `true` when they saved. Android's calendar app doesn't say whether it saved, so there it's `true` once the editor opened.

| Argument | Default |
| --- | --- |
| `title: String` | Needed |
| `starts: Date` | Needed |
| `ends: Date?` | `none` |
| `allDay: Bool` | `false` |
| `notes: String?` | `none` |

Like the contact picker, the editor is the system's, so it needs no permission. To show what's already there, see [Read the calendar](#read-the-calendar).

This program picks a guest from the contacts and puts the supper in the calendar:

<<< @/snippets/standalone/supper.twl

Ridge Bank's receipt for a bill offers a reminder of the next one, a month on:

<<< @/snippets/bank-calendar.twl

## Read the calendar

`await Calendar.events(from:, to:)` gives what's in the phone's calendars between two moments, earliest first. Reading does need a permission, `.calendar`: the phone asks the first time, with your reason from twila.toml.

```toml
[permissions]
calendar = "To show your plans beside the app's"
```

Someone who says no gets an empty list, as an empty day does, so ask `Permissions.status(.calendar)` which it was:

<<< @/snippets/standalone/agenda.twl

A `CalendarEvent` has `title`, `starts`, `ends`, `allDay`, `place: String?`, `notes: String?`, `calendar` (the one it's in, such as "Work") and `repeats`. Each time a repeating event happens is an event of its own, with its own `id`. The app can't change or delete the phone's events.

Tests start with an empty calendar; `addEvent(...)` puts an event in it. `twila drive addEvent "Dentist" <starts> <ends>` does the same in a driven app, with times in seconds since 1970.

## What the builds add

| Build | Adds |
| --- | --- |
| `twila build ios` | StoreKit 2 is part of iOS, so nothing for selling. The contact picker and the event editor are compiled in only for apps that call `Contacts.pick` or `Calendar.add`, each with an Info.plist reason: `NSContactsUsageDescription` ("To fill in a contact you pick.", or your `contacts` reason when `[permissions]` has one) and `NSCalendarsWriteOnlyAccessUsageDescription` ("To add an event you choose to your calendar.") |
| `twila build android` | Google Play Billing 8.3.0, only for apps that call `Store.products`, `buy`, `entitlements` or `restore`. It brings the `BILLING` permission. The picker and the editor are the system's (`ACTION_PICK`, `ACTION_INSERT`), so nothing more |

The Android dev host carries Play Billing too.

## Test it

Tests stand in for the store, the picker and the editor, on a phone too (`twila test --ios`, `--android`). The store sells any id at `"$0.99"`, each buy goes through, and the contact picker is closed, until a test says otherwise. A `{"native": "store.products", "result": [...]}` mock wins over the stand-in, as in Ridge Bank.

| Call | From then on |
| --- | --- |
| `products(["cookbook.pro.yearly"])` | The store sells only these ids. Buying another fails |
| `willBuy(.pending)` | Each `Store.buy` turns out so: `.purchased` (the default), `.pending`, `.cancelled` or `.failed` |
| `completePurchase("cookbook.pro.yearly")` | It's bought outside `Store.buy`, as when a parent approves it: the person owns it, and the app's `on purchase(t)` runs |
| `willPickContact("Kofi Boateng", phone: "0244123456")` | The next contact picker gives this contact. Without it, the person closes the picker |

`Calendar.add` is always saved in a test. `handedOff()` adds a line for each:

| Line | From |
| --- | --- |
| `bought cookbook.pro.yearly` | `Store.buy` going through, or `completePurchase` |
| `tried to buy cookbook.pro.yearly: pending` | `Store.buy` with `.pending`, `.cancelled` or `.failed` |
| `restored purchases` | `Store.restore()` |
| `picked Kofi Boateng`, `closed the contact picker` | `Contacts.pick()` |
| `added Supper with Kofi Boateng to the calendar` | `Calendar.add` |

Ridge Bank buys Premium, then waits for an approval that comes later:

<<< @/snippets/bank-premium-test.twl

It closes the picker once, then picks Akua:

<<< @/snippets/bank-contacts-test.twl

And adds the next bill to the calendar:

<<< @/snippets/bank-calendar-test.twl

## Drive it

```sh
twila drive launch cookbook.twl
twila drive willBuy pending
twila drive wait 'Get Pro for $4.99 a year'
twila drive tap 'Get Pro for $4.99 a year'
twila drive wait "Waiting for approval"
twila drive completePurchase cookbook.pro.yearly
twila drive willPickContact "Kate Bell" "(555) 564-8583"
twila drive handedOff
```

`products <id>...`, `willBuy <purchased|pending|cancelled|failed>`, `completePurchase <id>` and `willPickContact <name> <phone>` do what the test calls do, in a [driven app](/docs/drive). On the cookbook sample, `handedOff` then prints:

```
tried to buy cookbook.pro.yearly: pending
bought cookbook.pro.yearly
```

`logs` shows each store call and the `purchase` event: `app event purchase {"id":"test-1","product":"cookbook.pro.yearly",...}`.

## What tests don't prove

A test shows the app's logic for each outcome, not that the store sells anything. Real purchases need real products:

- **Products:** set them up in App Store Connect and the Play Console, with the same ids the app names. Until the store knows an id, `Store.products` leaves it out.
- **Trying it:** buy with a sandbox account on iOS, or a license tester on Google Play. On iOS you can also test locally with a StoreKit configuration file in Xcode. Twila doesn't make one for you.
- **Your server:** it must check each receipt with Apple or Google. Nothing on the phone does.

Check the store's sheet, a pending purchase, a restore and a renewal on both phones before you ship. Check the contact picker and the event editor on both phones too: on Android they're whichever contacts and calendar apps the phone has.

**Next:** take cards for real-world goods with [Card payments and the in-app browser](/docs/payments).
