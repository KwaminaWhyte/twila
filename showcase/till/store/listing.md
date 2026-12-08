# Till: Google Play listing

Everything the Play Console asks for, ready to paste. Status: ready to upload, not on the store yet.

Till is a demo. Every word of the listing says so, because Play rejects apps that look like they take payments but don't, and because people shouldn't think they can buy anything. Keep it that way.

## Store listing

**App name** (30 max, 24 used)

```
Till: Checkout Flow Demo
```

**Short description** (80 max, 78 used)

```
Try a full checkout: mobile money or card, every failure. No real money moves.
```

**Full description** (4000 max)

```
Till is a demo shop that shows a complete mobile checkout, from cart to receipt. It's for anyone who builds, designs or tests payment flows, and for the curious. No real money moves and nothing ships.

Fill a cart, then pay by mobile money or by card, and see what each step looks like when it works and when it doesn't:

- A mobile money payment approved on your phone
- A prompt you decline, or a wallet without enough money
- A prompt nobody answers, timing out after a minute
- Cancelling while you wait
- A card the bank declines, or a payment page you close
- Paying with no connection
- A wrong wallet number caught before anything is sent

Instead of a real payment provider, Till shows you what your phone or the card provider would show, and lets you choose what they say. It never asks for card numbers or PINs.

After paying you get a receipt you can share, and your past orders stay in the app.

No ads, no accounts and no tracking. Your cart and orders stay on your phone.

Till is a showcase app for Twila, a language for building native mobile apps. Its source shows how a real app talks to its own server and payment provider.
```

**App category:** Tools (not Finance or Shopping: it handles no money and sells nothing)

**Tags:** Developer tools, Demo, Design

**Contact email:** the developer account's support address (owner to fill in)

**Website:** https://twila.dev/showcase/

**Privacy policy URL:** https://twila.dev/showcase/till/privacy

## Graphics

| Asset | File | Spec |
| --- | --- | --- |
| App icon | `store/icon-512.png` | 512 x 512 PNG |
| Feature graphic | `store/feature-graphic.png` | 1024 x 500 PNG |
| Phone screenshots | `store/screenshots/*.png` from `store/screenshots.sh` | 2 to 8, 9:16, at least 1080 px tall |

Screenshots to take (the script takes them in this order):

1. `01-shop.png`: the shop, with its demo banner
2. `02-cart.png`: a cart with totals
3. `03-mobile-money.png`: checkout, the wallet number filled in
4. `04-prompt.png`: the phone prompt sheet
5. `05-waiting.png`: waiting for approval, the countdown
6. `06-declined.png`: a failure, "Not enough money in the wallet"
7. `07-receipt.png`: the receipt
8. `08-orders.png`: past orders

## Content rating (IARC questionnaire)

- Category: Utility, productivity, communication or other
- Violence, sexuality, language, controlled substances: No
- Gambling: No
- Interaction between users: No
- Shares location: No
- Digital purchases: No (nothing is sold; there's no Play Billing and no real payment)
- Expected rating: Everyone / PEGI 3

## Target audience and content

- Target age groups: 18 and over (a payments demo; simplest for review)
- Appeals to children: No
- Ads: No

## Financial features declaration

Play Console asks whether the app provides financial features. Answer: **My app doesn't provide any financial features.** Till takes no payments, holds no money, makes no loans and links to no bank or wallet. The mobile money and card screens are simulations inside the app.

## Data safety form

- Does your app collect or share any of the required user data types? **No**
- Encrypted in transit: Not applicable
- Deletion requests: Not applicable; the cart and orders are on the phone and go with the app

Why "no": the wallet number typed at checkout is only used on the screen (the receipt shows its last four digits) and is kept with the order on the phone. Nothing is sent anywhere: the payment "provider" is code inside the app. Till has no analytics, ads or crash reporting SDKs. "Share receipt" opens Android's share sheet with text the person then chooses to send.

## App access

All functionality is available without special access. Note for reviewers (paste into "App access" or the review notes):

```
Till is a checkout demo. No real payments happen. To see a payment succeed: add any product, open Cart, tap Checkout, enter any 9 to 15 digit number (for example 0244123456), tap Pay, then tap Approve on the "Your phone's prompt" sheet. For a card, pick Card and tap the Pay button on the "Card payment" sheet.
```

## Release notes for 1.0.0

```
First release: a demo checkout with mobile money and card, every failure state, receipts and order history.
```
