---
title: "Storage and files"
description: "SQLite storage and file access."
lastUpdated: 1796342400000
prev: {"text": "HTTP and JSON", "link": "/docs/http-json"}
next: {"text": "Time and money", "link": "/docs/time-money"}
---

# Storage and files

Use [`stored state`](/docs/state) for structured application data that should restore automatically. Use `files` when the application needs to read or write a text document in its own folder.

## Persist structured data

Todos stores `List<Todo>` directly. Notes stores both pending and synced notes, so closing the process does not lose the upload queue. The runtime serializes these values and persists updates atomically; native storage uses SQLite.

You do not need to open a database or write SQL to use stored state. The currently exposed `storage` module provides `clear() async ! StorageError`; it is not a general SQL query interface. Clearing storage is destructive and should be a deliberate app action.

Local persistence does not imply remote synchronization. Notes implements its own retry loop and server acknowledgement, explained in [HTTP and JSON](/docs/http-json#retry-an-upload-deliberately).

## Read and write a text file

Import `files`. Its current signatures are:

<<< @/snippets/file-api.kn

Both operations are asynchronous and may fail with `FileError`. A write has no return value. A successful read returns a `String`.

This handler comes from a runtime test:

<<< @/snippets/file-save.kn

The write catch records the error and returns, so reading happens only after a successful save. The read catch instead supplies an error message as a fallback string. In an app, choose separate status state if file content and error messages need distinct presentation.

## Stay inside the app folder

Use relative paths such as `notes/today.txt`. Absolute paths, `..` traversal and empty paths are rejected. The runtime creates parent directories when writing and writes through a temporary file before renaming it into place. A missing read fails with an explanatory message.

This API handles app-private text files. It does not open a system document picker or grant access to arbitrary user files. Those integrations require platform support beyond this API.

Headless runtime tests can use an in-memory file backend, so a passing test alone does not demonstrate persistence across processes. Test restart behavior using the intended native host and app data directory.
