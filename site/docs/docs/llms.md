---
title: "llms.txt"
description: "An index of Markdown documentation for agents."
lastUpdated: 1796342400000
prev: {"text": "Editor support", "link": "/docs/editor"}
next: {"text": "Using Kente with an agent", "link": "/docs/agents"}
---

# llms.txt

[Open llms.txt](/llms.txt) for a small index linking to each documentation guide as Markdown. An agent can read the relevant pages without extracting the website's navigation and decorative UI.

## What is published with the site

The site build generates the index and a Markdown export of every docs page. Code excerpts are expanded into fenced blocks, and navigation links point to other Markdown exports. The status summary and coming-later list come from the site's shared configuration.

The index is a directory of guides rather than the complete language specification. Read the pages relevant to the task, then consult the repository's language spec and compiling examples for authoritative detail. Remaining content gaps are marked with TODO comments.

## What release versioning means

The architecture plan says the language reference will be published as `llms.txt` on the website and versioned with each release. That describes a documentation delivery goal: an agent should be able to use reference material matching a compiler release.

It does not itself create a website, a docs deployment or a released compiler. The website and docs now exist in this repository's `site/` project. A public domain and deployment still need to be configured, and the complete release-versioned reference remains a roadmap task.

`kente docs --llm` is also **Coming later**. Use the generated website index and repository source today. See [Using Kente with an agent](/docs/agents) for a practical check-and-drive workflow.

<!-- TODO: Publish the complete language reference and release versioning policy. -->
