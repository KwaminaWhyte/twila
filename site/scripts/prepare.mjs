import { readFile, writeFile, mkdir, readdir, rm } from 'node:fs/promises'
import { existsSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import path from 'node:path'
const root = fileURLToPath(new URL('../', import.meta.url))
const settings = JSON.parse(await readFile(path.join(root, 'site.config.json'), 'utf8'))
const groups = JSON.parse(await readFile(path.join(root, '.vitepress/navigation.json'), 'utf8'))
const publicDir = path.join(root, 'public')
await mkdir(path.join(publicDir, 'docs'), { recursive: true })
const escape = value => value.replace(/[&<>"']/g, char => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&apos;' })[char])
const mark = '<path fill="#F2B705" d="M0 0h32v8H0zM0 24h32v8H0zM12 0h8v32h-8z"/><path fill="#1E7B4A" d="M0 12h32v8H0zM0 0h8v32H0z"/><path fill="#C1272D" d="M24 0h8v32h-8zM12 12h8v8h-8z"/><path fill="#121212" d="M0 12h8v8H0zM24 0h8v8h-8zM12 24h8v8h-8z"/>'
await writeFile(path.join(publicDir, 'favicon.svg'), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">${mark}</svg>\n`)
await writeFile(path.join(publicDir, 'social.svg'), `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630" viewBox="0 0 1200 630"><rect width="1200" height="630" fill="#FAF7F0"/><g transform="translate(80 70) scale(1.8)">${mark}</g><g fill="#121212" font-family="system-ui,sans-serif"><text x="160" y="116" font-size="46" font-weight="700">${escape(settings.name)}</text><text x="80" y="280" font-size="74" font-weight="750">Native apps, woven</text><text x="80" y="370" font-size="74" font-weight="750">in one language.</text><text x="80" y="460" font-size="26">${escape(settings.status.label)}. In early development.</text></g><path fill="#F2B705" d="M0 600h1200v30H0z"/><path fill="#1E7B4A" d="M400 600h400v30H400z"/><path fill="#C1272D" d="M800 600h400v30H800z"/></svg>\n`)
const replace = value => value.replaceAll('%PRODUCT%', settings.name).replaceAll('%GITHUB%', settings.githubUrl).replaceAll('%PLATFORMS%', settings.status.label).replaceAll('%STATUS%', settings.status.summary)
const examples = JSON.parse(await readFile(path.join(root, '.vitepress/examples.json'), 'utf8'))
const groupTitle = page => page.slug.startsWith('ridge-bank') ? 'Ridge Bank: ' : ''
const exampleCards = group => (group ? examples.filter(g => g.title === group) : examples).flatMap(g => g.items).filter(page => page.slug && (group || page.level)).map(page => `- [${page.title}](/examples/${page.slug}.md): ${page.description}`).join('\n')
// One Markdown export per page: docs/docs/x.md -> public/docs/x.md, docs/examples.md -> public/examples.md,
// docs/examples/a/b.md -> public/examples/a/b.md.
async function exportPage(source, target) {
  let markdown = replace(await readFile(source, 'utf8'))
  markdown = markdown.replace(/^---\n[\s\S]*?\n---\n/, '')
  markdown = markdown.replace(/^<<< @\/snippets\/([^{\s]+)(\{[^}]*\})?$/gm, (_, filename) => `SNIPPET_INCLUDE:${filename}`)
  const includes = [...markdown.matchAll(/SNIPPET_INCLUDE:(.+)/g)]
  for (const [, filename] of includes) {
    const sample = await readFile(path.join(root, 'docs/snippets', filename), 'utf8')
    const language = filename.endsWith('.twl') ? 'twl' : filename.endsWith('.toml') || filename.endsWith('twila.lock') ? 'toml' : filename.endsWith('.json') ? 'json' : filename.endsWith('.swift') ? 'swift' : filename.endsWith('.kt') ? 'kotlin' : 'text'
    markdown = markdown.replace(`SNIPPET_INCLUDE:${filename}`, '```' + language + '\n' + sample + '```')
  }
  markdown = markdown.replace(/<DocsIndex group="([^"]+)" \/>/g, (_, title) => groups.find(group => group.title === title).items.map(page => `- [${page.title}](/docs/${page.slug}.md): ${page.description}`).join('\n'))
  markdown = markdown.replace(/<ExampleCards( group="([^"]+)")? \/>/g, (_, __, group) => exampleCards(group))
  markdown = markdown.replace(/<div class="docs-welcome">[\s\S]*?<\/div>/g, '[What is Twila?](/docs/introduction.md): A whole app in 22 lines, and the five ideas behind it.\n\n[Tutorial](/docs/tutorial.md): Build a market list in five steps.')
  markdown = markdown.replace(/<div class="example-shots">[\s\S]*?<\/div>\n*/g, '')
  markdown = markdown.replace(/^::: details (.+)$/gm, '$1:').replace(/^:::\s*$/gm, '').replace(/^::: (warning|tip|info|danger|note) ?(.*)$/gm, (_, kind, title) => `**${title || kind}:**`)
  markdown = markdown.replace('<DocsIndex />', groups.map(group => `## ${group.title}\n\n${group.items.map(page => `- [${page.title}](/docs/${page.slug}.md): ${page.description}`).join('\n')}`).join('\n\n'))
  markdown = markdown.replace('<InstallCommand />', settings.installCommand ? '```sh\n' + settings.installCommand + '\n```' : 'Install command: Coming with the alpha.')
  markdown = markdown.replace(/<Badge[^>]*text="([^"]+)"[^>]*\/>/g, '**$1**')
  markdown = markdown.replace(/\]\(\/docs\/([a-z0-9-]+)(#[^)]*)?\)/g, '](/docs/$1.md$2)')
  markdown = markdown.replace(/\]\(\/examples(\/[a-z0-9/-]+)?(#[^)]*)?\)/g, (_, page, hash) => `](/examples${page ?? ''}.md${hash ?? ''})`)
  await mkdir(path.dirname(target), { recursive: true })
  await writeFile(target, markdown.trim() + '\n')
}
for (const file of await readdir(path.join(root, 'docs/docs'))) {
  if (file.endsWith('.md')) await exportPage(path.join(root, 'docs/docs', file), path.join(publicDir, 'docs', file))
}
await exportPage(path.join(root, 'docs/examples.md'), path.join(publicDir, 'examples.md'))
for (const file of await readdir(path.join(root, 'docs/examples'), { recursive: true })) {
  if (file.endsWith('.md')) await exportPage(path.join(root, 'docs/examples', file), path.join(publicDir, 'examples', file))
}
// The complete agent reference comes from `twila docs --llm`, when a twila binary is at hand:
// $TWILA, or a build in this repository. Hosts without one build the site without it.
const twila = [process.env.TWILA, path.join(root, '../target/release/twila'), path.join(root, '../target/debug/twila')].find(bin => bin && existsSync(bin))
let reference = ''
if (twila) {
  try {
    const full = execFileSync(twila, ['docs', '--llm'], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
    await writeFile(path.join(publicDir, 'llms-full.txt'), full)
    reference = `- [Complete reference](/llms-full.txt): the language, the standard library, the CLI and every error code in one file, about ${Math.round(Buffer.byteLength(full) / 4)} tokens, from \`twila docs --llm\`. Prefer it for writing code.\n`
  } catch (error) {
    console.warn(`twila docs --llm failed (${error.message.split('\n')[0]}); building without llms-full.txt.`)
  }
}
if (!reference) await rm(path.join(publicDir, 'llms-full.txt'), { force: true })
const llms = `# ${settings.name}\n\n> ${settings.tagline}\n\n${settings.status.summary} Coming later: ${settings.status.comingLater.join('; ')}. Performance targets are goals, not results; the Performance page's measured numbers say which device and method they come from.\n\nThis is a site documentation index, not a complete language specification. Pages have TODO comments where verified reference material is still needed. Only use code from these pages and the repository's examples. Whole programs on these pages pass twila check, except the error pages' deliberate mistakes; shorter samples are exact excerpts of programs that pass.\n\n## Overview\n\n${reference}- [Documentation index](/docs/index.md): All documentation sections.\n- [E0131](/docs/e0131.md): A text pattern's braces need a new name, with text between two names.\n- [E0132](/docs/e0132.md): A theme text token names a font the app doesn't have, often a misspelled weight.\n- [E0204](/docs/e0204.md): An operator that doesn't work on these types, such as adding text to a number.\n- [E0306](/docs/e0306.md): A try, await or catch that isn't needed, including await go on a screen that hands nothing back.\n- [E0307](/docs/e0307.md): back with in a screen that returns nothing.\n- [E0708](/docs/e0708.md): Missing, revoked or expired Apple Development signing certificate.\n\n${groups.map(group => `## ${group.title}\n\n${group.items.map(page => `- [${page.title}](/docs/${page.slug}.md): ${page.description}`).join('\n')}`).join('\n\n')}\n\n## Examples\n\nWhole apps from the repository's examples folder, each with a guide: what it does, how to run it, a walk through its code and its full source.\n\n- [All examples](/examples.md): Every example, with what each one teaches.\n${examples.flatMap(group => group.items).filter(page => page.slug).map(page => `- [${groupTitle(page)}${page.title}](/examples/${page.slug}.md): ${page.description}`).join('\n')}\n`
await writeFile(path.join(publicDir, 'llms.txt'), llms)
console.log(`Prepared Markdown exports, llms.txt${reference ? ', llms-full.txt' : ''}, favicon and social card.`)
