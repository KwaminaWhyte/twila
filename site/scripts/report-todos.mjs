import { readFile, writeFile, readdir } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
const root = fileURLToPath(new URL('../', import.meta.url))
async function walk(dir) {
  const files = []
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const location = path.join(dir, entry.name)
    if (entry.isDirectory()) files.push(...await walk(location))
    else if (entry.name.endsWith('.md')) files.push(location)
  }
  return files.sort()
}
let report = '# Content TODOs\n\nGenerated from HTML TODO comments in the authored Markdown. Run `npm run report:todos` after content edits.\n\n'
for (const file of await walk(path.join(root, 'docs'))) {
  const body = await readFile(file, 'utf8')
  const todos = [...body.matchAll(/<!--\s*TODO:\s*([\s\S]*?)-->/g)]
  if (todos.length) report += `## ${path.relative(root, file)}\n\n${todos.map(match => '- ' + match[1].trim()).join('\n')}\n\n`
}
report += '## site.config.json\n\n- Choose the public domain and replace the reserved siteUrl placeholder.\n- Set a real installCommand when an alpha installer is published.\n- Confirm and replace the licence placeholder.\n'
await writeFile(path.join(root, 'notes', 'todos.md'), report)
console.log('Wrote notes/todos.md')
