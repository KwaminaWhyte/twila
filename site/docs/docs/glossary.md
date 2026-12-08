---
title: "Glossary"
description: "The words these docs use, each defined once."
lastUpdated: 1796774400000
prev: {"text":"The twila CLI","link":"/docs/cli"}
next: {"text":"Error index","link":"/docs/error-index"}
---

# Glossary

The words these docs use, each defined once, in alphabetical order.

### AGENTS.md

A file of rules and commands for AI agents at the top of an app's folder: read the reference first, check after every edit, test, format, where things are, and the layout to keep to. `twila new` writes one, with a `CLAUDE.md` that imports it and a `.mcp.json` that registers `twila mcp`. See [Using Twila with an agent](/docs/agents).

### App

The root of a program, declared with `app`. Every program has one. It either has its own `view` or starts a screen with `start`, and its state is shared with every screen as `app.name`. See [Navigation](/docs/navigation).

### Background refresh

A moment the phone gives the app after it has left the screen, when the app's `on backgroundRefresh` runs. The phone decides when; `[background] refresh` in twila.toml sets the least minutes between two. See [Push and background refresh](/docs/push#background-refresh).

### Binding

A connection that lets a control or component change a value it doesn't own, written `$name`, as in `TextField("Name", text: $name)`. See [Bindings](/docs/bindings).

### Channel

A named stream of [over-the-air updates](/docs/updates), such as `production` or `staging`, with its own signed `manifest.json`. A build follows the channel of the environment it was built for, or `[updates] channel`.

### Component

A reusable piece of UI you declare with `component`, with typed parameters and, optionally, its own state. Use it like a built-in view: `TodoRow($todo)`. See [Views and layout](/docs/views#your-own-views-components).

### Credential

What `Auth.signIn` gives: who signed in (`provider`, `user`, `email`, `name`) and their tokens (`idToken`, `accessToken`, `refreshToken`, `expires`, `code`). Keep it in `secure stored state` to stay signed in. See [Sign-in](/docs/sign-in#what-comes-back).

### Derived

A value computed from state with `derived`, recomputed when what it reads changes: `derived left = todos.count { !it.done }`. See [State](/docs/state).

### Dev host

An app installed on a phone or simulator that runs your code during `twila dev` and receives each save. Release builds don't use it. It carries a build stamp of the sources it was built from; `twila dev` warns about one built from other sources, and `twila test` and `twila drive` refuse it. Rebuild it after you pull or switch branches. See [Android](/docs/android#install-the-dev-host) and [iOS](/docs/ios#keep-the-dev-host-current).

### Dark twin

An asset named like another with `~dark` before the extension, such as `assets/logo~dark.png` beside `logo.png`. In dark mode `Image("logo.png")` shows the twin. See [A picture for dark mode](/docs/theming#a-picture-for-dark-mode).

### Debounce

Waiting until changes stop before acting, as a search does while someone types. In Twila it's `on change(query)` that starts with `await time.sleep(0.3)`: a newer change cancels the run still sleeping. See [React to a change](/docs/state#react-to-a-change).

### Diagnostic

A message from `twila check` about your code, with a stable code such as E0204, an explanation and often a fix. See the [error index](/docs/error-index).

### Entitlement

Something the person owns from the app's store: a product bought once, or a subscription that hasn't run out. `Store.entitlements()` lists them as `Transaction`s. See [In-app purchases](/docs/purchases#what-the-person-owns).

### Entity

A shared, changing object declared with `entity`: everyone holding it sees the same one. Used for game objects. See [Entities](/docs/entities).

### Enum

A value that is one of a fixed set of cases, each with its own data. See [Enums](/docs/enums).

### Fix-it

A change a diagnostic offers to make for you, shown under `help:`. Each has a confidence, `high` or `medium`. `twila fix` applies the `high` ones, `twila fix --all` the `medium` ones too, and an editor offers them as quick fixes.

### Game

A canvas scene with a tick loop, declared with `game`, drawn on the GPU. See [Games](/docs/games).

### Handler

Code that runs when something happens: a button's block, `on appear`, `on change(query)`, `on open(link)`. Handlers change state; views don't. See [Views and layout](/docs/views#handlers).

### Headless

Running an app with no window and no phone, for tests, `twila run --headless` and `twila drive launch`. Native calls are logged and answered from mocks.

### Hosted checkout

A payment provider's own page that takes the card, then sends the person back to the app. `Browser.checkout` shows it and gives the address it came back to. See [Card payments](/docs/payments#pay-on-the-provider-s-page).

### Hot reload

Loading your saved code into the running app without restarting it, keeping state that still fits. See [Dev mode](/docs/dev-mode).

### twila.lock

The file `twila add`, `remove` and `install` write beside twila.toml: every package's exact version, its source and, for git, its commit. Commit it, so every build uses the same code. See [Packages](/docs/packages#twila-lock).

### Language server

`twila lsp`: the program an editor starts to show errors as you type, quick fixes, completion, hover, go to definition and rename for `.twl` files, over the Language Server Protocol. See [Editor support](/docs/editor).

### Live Activity

A widget on the lock screen and in the Dynamic Island while something is under way, such as a transfer or an install; an ongoing notification on Android. Started with `LiveActivity.start(widget)`. See [Widgets and Live Activities](/docs/widgets#live-activities).

### MCP server

`twila mcp`: the program an AI agent's client starts to get the `twila` CLI as tools, such as `check`, `fix`, `run`, `drive_tap` and `screenshot`, over the Model Context Protocol. See [The MCP server](/docs/mcp).

### Mock

A canned answer for an HTTP request or a native call, kept in a `.mocks.json` file beside the app's entry file or in the [project folder's](#project-folder) `mocks/` folder. See [Tests](/docs/tests#mock-requests-and-native-calls).

### Module

One `.twl` file, or a library such as `http` brought in with `use`. See [Modules](/docs/modules).

### Native module

Your own Swift and Kotlin, declared in Twila with `extern module` or `extern component`. See [Native modules](/docs/native-modules).

### Optional

A value that may be missing, written `T?`. The missing value is `none`. See [Optionals](/docs/optionals).

### Over-the-air update

A new version of the app's Twila program and assets, signed by `twila publish-update` and fetched by apps already installed, without a store review. It can't change native code. See [Over-the-air updates](/docs/updates).

### Package

A folder of Twila code with its own twila.toml (`[package] name, version`), and Swift and Kotlin if it needs them, added with `twila add` and imported in quotes: `use "charts" { Sparkline }`. See [Packages](/docs/packages).

### Project folder

The folder that holds an app's twila.toml, `assets/`, `locales/`, `mocks/`, `native/`, `stored.lock`, `twila.lock` and `.env`. It's the entry file's folder, or that folder's parent when the entry is in a folder called `app/` with no twila.toml of its own. In a `twila new` project, the entry is `app/app.twl`, so the project folder is the one above `app/`. See [What twila new makes](/docs/quick-start#what-twila-new-makes).

### Push token

The address the phone's push service (APNs on iOS, FCM on Android) gives the app. The app's `on pushToken(token)` sends it to the server, which sends messages to it. See [Push and background refresh](/docs/push#the-push-token).

### Receipt

A `Transaction`'s proof of purchase, for the app's server to check with the store: the signed transaction (a JWS) from Apple, the purchase token from Google. See [Your server checks the receipt](/docs/purchases#your-server-checks-the-receipt).

### Rollout

The share of phones, 0 to 100 %, that take a channel's update. Widening it reaches more phones; nobody who has the update loses it. See [Over-the-air updates](/docs/updates#channels-rollouts-and-rollbacks).

### Screen

A page the person navigates to, declared with `screen`, with typed parameters, its own state and functions. Not to be confused with the `Screen(title: ...)` view, which draws a page's title bar. See [Navigation](/docs/navigation#two-kinds-of-screen).

### Shared view

A view given a name with `shared:`. When a screen goes on, a view on the screen leaving flies into the view with the same name on the screen arriving. See [Fly a view between screens](/docs/animation#fly-a-view-between-screens).

### Stand-in

What answers for the phone in tests, `twila drive` and headless runs: permissions, hand-offs, location, the camera, the pickers, the scanner, audio, sign-in pages, the store, the contact picker, the calendar editor, push messages and background refreshes. Nothing is asked, opened, bought or recorded for real, and `handedOff()` lists what the app asked for. See [Location, photos, scanning and audio](/docs/location-media#test-it).

### State

Data an app, screen or component owns and shows, declared with `state`. Changing it updates the views that read it. See [State](/docs/state).

### Stored entity

An `entity` whose records are kept in SQLite on the device, declared with `stored entity`. Its name is its table: `Payee.all`, `Payee.insert(p)`. See [Local database](/docs/local-database).

### Stored state

State saved on the device and restored at launch, declared with `stored state`. See [State](/docs/state).

### Task

Work started by an `async` handler or function. A task belongs to the screen that started it and stops when that screen goes away. See [Async](/docs/async).

### Test

A `test` block that launches the app and uses it by tapping and typing. See [Tests](/docs/tests).

### Theme token

A named color, text style, radius or space from the app's `theme`, used with a leading dot: `.primary`, `.title`. See [Theming](/docs/theming).

### Type

A named record with fields, declared with `type`. Types are values: assigning one copies it. See [Types](/docs/types).

### View

A description of what's on screen: a built-in view such as `Text` or `Button`, a component, or a `view` block that holds them. Views read state; they never change it. See [Views and layout](/docs/views).

### Wallet token

What Apple Pay or Google Pay gives for a payment the person approved: the card, encrypted for your payment provider. The app sends it to its server, which charges it. See [Card payments](/docs/payments#pay-with-apple-pay-or-google-pay).

### Web preview

The browser host for `twila dev --web`. It draws HTML stand-ins for native controls, for fast iteration. Check the real look on a phone.

### Widget

A component declared with `widget` that the phone shows outside the app: on the home screen, or as a [Live Activity](#live-activity). The app draws it with `Widgets.update`, and the phone keeps the drawing. See [Widgets and Live Activities](/docs/widgets).

**Next:** look up a diagnostic in the [Error index](/docs/error-index).
