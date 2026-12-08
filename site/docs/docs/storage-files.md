---
title: "Storage and files"
description: "Saved state on the device, and text files in the app's folder."
lastUpdated: 1796601600000
prev: {"text":"Realtime and offline","link":"/docs/realtime"}
next: {"text":"Local database","link":"/docs/local-database"}
---

# Storage and files

For app data, declare it `stored state` and Twila saves and restores it for you; for text documents, `use files` to read and write in the app's own folder.

## Saved app data

<<< @/snippets/todo-state.twl{1}

That one word, `stored`, is the whole setup: no database to open, no SQL. The list is restored at launch and saved after every change, with atomic writes. On phones it lives in SQLite. See [State and stored state](/docs/state#what-stored-state-promises) for what that does and doesn't promise.

`use storage` gives one function, `storage.clear()`, which erases everything the app has stored. It is `async` and can fail with `StorageError`. Call it only from a deliberate action, such as a sign-out button. It clears `secure stored state` too, and the [cached answers](/docs/realtime#cached-answers) of `get(..., cache:)`.

## Records

A growing set of records, such as contacts or saved recipients, is better as a `stored entity`: each record is a row in SQLite, with typed queries and indexes. See [Local database](/docs/local-database).

## Secrets

A session token or a PIN doesn't belong in plain stored state. Write `secure stored state` instead, and it's kept in the Keychain on iOS or encrypted with the Keystore on Android. See [Secure storage and biometrics](/docs/secure-storage).

## Read and write text files

`use files` gives three functions:

<<< @/snippets/file-api.twl

`read` and `write` are `async` and can fail with `FileError`; `pick` opens the phone's document picker, see [the pickers](/docs/location-media#photos-files-and-the-camera). This handler from the runtime's tests writes a file and reads it back:

<<< @/snippets/file-save.twl

If the write fails, the handler records the error and returns, so it never reads. The read's `catch` shows the error message in place of the file's text.

## Paths

Use paths relative to the app's folder, such as `notes/today.txt`. Absolute paths, `..` and empty paths are refused. A write creates missing folders, and writes a temporary file before renaming it into place, so a crash can't leave half a file. Reading a file that isn't there fails with a message saying so.

`read` and `write` only reach the app's own folder. To read a document from elsewhere on the phone, `files.pick` copies the picked files into the app's folder first and gives their paths.

Headless tests keep files in memory, so a passing test doesn't prove a file survives a restart. Check that on a phone.

**Next:** keep records with typed queries in [Local database](/docs/local-database).
