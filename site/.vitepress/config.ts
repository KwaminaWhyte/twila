import { defineConfig } from 'vitepress'
import { fileURLToPath } from 'node:url'
import settings from '../site.config.json'
import groups from './navigation.json'
import exampleGroups from './examples.json'
import grammar from './twila.tmLanguage.json'

export default defineConfig({
  srcDir: 'docs',
  outDir: '.vitepress/dist',
  title: settings.name,
  description: settings.tagline,
  lang: 'en',
  cleanUrls: true,
  lastUpdated: true,
  appearance: true,
  sitemap: { hostname: settings.siteUrl },
  head: [
    ['meta', { name: 'theme-color', content: '#FAF7F0' }],
    ['link', { rel: 'icon', type: 'image/svg+xml', href: '/favicon.svg' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:site_name', content: settings.name }],
    ['meta', { property: 'og:image', content: `${settings.siteUrl}/social.svg` }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    ['meta', { name: 'twitter:image', content: `${settings.siteUrl}/social.svg` }]
  ],
  transformPageData(pageData) {
    if (!pageData.lastUpdated) pageData.lastUpdated = Date.parse(`${settings.updated}T00:00:00Z`)
  },
  transformHead({ pageData }) {
    const path = pageData.relativePath.replace(/index\.md$/, '').replace(/\.md$/, '')
    const url = `${settings.siteUrl}/${path}`
    return [
      ['link', { rel: 'canonical', href: url }],
      ['meta', { property: 'og:url', content: url }],
      ['meta', { property: 'og:title', content: `${pageData.title} | ${settings.name}` }],
      ['meta', { property: 'og:description', content: pageData.description || settings.tagline }],
      ['meta', { name: 'twitter:title', content: `${pageData.title} | ${settings.name}` }],
      ['meta', { name: 'twitter:description', content: pageData.description || settings.tagline }]
    ]
  },
  markdown: {
    theme: 'github-dark',
    languages: [grammar],
    config(md) {
      md.core.ruler.before('normalize', 'site-settings', state => {
        state.src = state.src.replaceAll('%PRODUCT%', settings.name).replaceAll('%GITHUB%', settings.githubUrl).replaceAll('%PLATFORMS%', settings.status.label).replaceAll('%STATUS%', settings.status.summary)
      })
    }
  },
  vite: { publicDir: fileURLToPath(new URL('../public', import.meta.url)) },
  themeConfig: {
    siteTitle: false,
    nav: [
      { text: 'Docs', link: '/docs/', activeMatch: '/docs/' },
      { text: 'Examples', link: '/examples', activeMatch: '^/examples' },
      { text: 'Showcase', link: '/showcase/', activeMatch: '^/showcase' },
      { text: 'Blog', link: '/blog' }
    ],
    socialLinks: [{ icon: 'github', link: settings.githubUrl }],
    search: { provider: 'local' },
    sidebar: {
      '/docs/': [
        { text: 'Documentation', link: '/docs/' },
        ...groups.map(group => ({
          // VitePress shows a group's text as HTML: the icon goes before it.
          text: group.icon ? `<span class="sb-icon sb-${group.icon}" aria-hidden="true"></span>${group.title}` : group.title,
          items: group.items.map(page => ({ text: page.title + (page.coming ? ' · Coming later' : ''), link: `/docs/${page.slug}` }))
        }))
      ],
      // '/examples' (no slash) also matches the index page, examples.md.
      '/examples': exampleGroups.map(group => ({
        text: `<span class="sb-icon sb-${group.icon}" aria-hidden="true"></span>${group.title}`,
        items: group.items.map(page => ({ text: page.title, link: page.slug ? `/examples/${page.slug}` : '/examples' }))
      }))
    },
    outline: { level: [2, 3], label: 'On this page' },
    editLink: { pattern: `${settings.githubUrl}/edit/${settings.branch}/site/docs/:path`, text: 'Edit this page on GitHub' },
    lastUpdated: { text: 'Last updated', formatOptions: { dateStyle: 'medium', timeZone: 'Africa/Accra' } },
    docFooter: { prev: 'Previous page', next: 'Next page' }
  }
})
