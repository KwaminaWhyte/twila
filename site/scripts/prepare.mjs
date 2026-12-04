import { readFile, writeFile, mkdir, readdir } from 'node:fs/promises'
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
for (const file of await readdir(path.join(root, 'docs/docs'))) {
  if (!file.endsWith('.md')) continue
  let markdown = replace(await readFile(path.join(root, 'docs/docs', file), 'utf8'))
  markdown = markdown.replace(/^---\n[\s\S]*?\n---\n/, '')
  markdown = markdown.replace(/^<<< @\/snippets\/(.+)$/gm, (_, filename) => `SNIPPET_INCLUDE:${filename}`)
  const includes = [...markdown.matchAll(/SNIPPET_INCLUDE:(.+)/g)]
  for (const [, filename] of includes) {
    const sample = await readFile(path.join(root, 'docs/snippets', filename), 'utf8')
    markdown = markdown.replace(`SNIPPET_INCLUDE:${filename}`, '```' + (filename.endsWith('.kn') ? 'kn' : filename.endsWith('.toml') ? 'toml' : 'text') + '\n' + sample + '```')
  }
  markdown = markdown.replace(/<DocsIndex group="([^"]+)" \/>/g, (_, title) => groups.find(group => group.title === title).items.map(page => `- [${page.title}](/docs/${page.slug}.md): ${page.description}`).join('\n'))
  markdown = markdown.replace(/<div class="docs-welcome">[\s\S]*?<\/div>/g, '[Quick start](/docs/quick-start.md): Run a small native app.\n\n[Examples](/examples): Explore the supplied programs.')
  markdown = markdown.replace('<DocsIndex />', groups.map(group => `## ${group.title}\n\n${group.items.map(page => `- [${page.title}](/docs/${page.slug}.md): ${page.description}`).join('\n')}`).join('\n\n'))
  markdown = markdown.replace('<InstallCommand />', settings.installCommand ? '```sh\n' + settings.installCommand + '\n```' : 'Install command: Coming with the alpha.')
  markdown = markdown.replace(/<Badge[^>]*text="([^"]+)"[^>]*\/>/g, '**$1**')
  markdown = markdown.replace(/\]\(\/docs\/([a-z0-9-]+)(#[^)]*)?\)/g, '](/docs/$1.md$2)')
  await writeFile(path.join(publicDir, 'docs', file), markdown.trim() + '\n')
}
const llms = `# ${settings.name}\n\n> ${settings.tagline}\n\n${settings.status.summary} Coming later: ${settings.status.comingLater.join('; ')}. Performance numbers are goals, not results.\n\nThis is a site documentation index, not a complete language specification. Pages have TODO comments where verified reference material is still needed. Only use supplied code examples.\n\n## Overview\n\n- [Documentation index](/docs/index.md): All documentation sections.\n- [E0204](/docs/e0204.md): Adding text to a number.\n- [E0708](/docs/e0708.md): Missing or invalid iPhone signing certificate.\n\n${groups.map(group => `## ${group.title}\n\n${group.items.map(page => `- [${page.title}](/docs/${page.slug}.md): ${page.description}`).join('\n')}`).join('\n\n')}\n`
await writeFile(path.join(publicDir, 'llms.txt'), llms)
console.log('Prepared Markdown exports, llms.txt, favicon and social card.')
