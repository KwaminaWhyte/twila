// Every excerpt row in docs/snippets/README.md must still match the
// repository's file today: the first table with common indentation
// removed, the example guides byte-for-byte. A row that fails names the
// excerpt and where the lines are now, if they moved.
import { readFile } from 'node:fs/promises'
import { existsSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const site = fileURLToPath(new URL('../', import.meta.url))
const repo = path.join(site, '..')
const snippets = path.join(site, 'docs', 'snippets')
const manifest = await readFile(path.join(snippets, 'README.md'), 'utf8')
const row = /^\| `([^`]+)` \| `([^`]+)` \| `([0-9a-f]+)` \| (\d+)-(\d+) \|$/

function dedent(lines) {
  const indents = lines.filter(l => l.trim()).map(l => l.match(/^[ \t]*/)[0].length)
  const cut = indents.length ? Math.min(...indents) : 0
  return lines.map(l => (l.trim() ? l.slice(cut) : ''))
}
const trimEnd = text => text.replace(/\n+$/, '')

let section = 'api'
let checked = 0
const failures = []
for (const line of manifest.split('\n')) {
  if (line.startsWith('## Example guides')) section = 'guides'
  else if (line.startsWith('## ')) section = 'other'
  const m = line.match(row)
  if (!m || section === 'other') continue
  const [, excerpt, source, , from, to] = m
  const excerptFile = path.join(snippets, excerpt)
  const sourceFile = path.join(repo, source)
  if (!existsSync(excerptFile)) { failures.push(`${excerpt}: no such excerpt`); continue }
  if (!existsSync(sourceFile)) { failures.push(`${excerpt}: ${source} is gone`); continue }
  const want = trimEnd(await readFile(excerptFile, 'utf8'))
  const lines = (await readFile(sourceFile, 'utf8')).split('\n')
  const take = (a, b) => {
    const part = lines.slice(a - 1, b)
    return trimEnd((section === 'api' ? dedent(part) : part).join('\n'))
  }
  checked++
  if (take(+from, +to) === want) continue
  const count = want.split('\n').length
  let moved = ''
  for (let a = 1; a + count - 1 <= lines.length; a++) {
    if (take(a, a + count - 1) === want) { moved = `; the same lines are at ${a}-${a + count - 1} now`; break }
  }
  failures.push(`${excerpt}: ${source} ${from}-${to} has changed${moved}`)
}

if (failures.length) {
  console.error(`${failures.length} of ${checked} excerpts don't match their sources:\n  ${failures.join('\n  ')}`)
  console.error('Copy the lines again, update the row in docs/snippets/README.md and check the prose around the excerpt.')
  process.exit(1)
}
console.log(`${checked} excerpts match their sources`)
