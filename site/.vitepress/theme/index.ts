import DefaultTheme from 'vitepress/theme'
import type { Theme } from 'vitepress'
import Layout from './Layout.vue'
import LandingPage from './components/LandingPage.vue'
import DocsIndex from './components/DocsIndex.vue'
import ExampleCards from './components/ExampleCards.vue'
import InstallCommand from './components/InstallCommand.vue'
import './style.css'
import './experience.css'

export default {
  extends: DefaultTheme,
  Layout,
  enhanceApp({ app }) {
    app.component('LandingPage', LandingPage)
    app.component('DocsIndex', DocsIndex)
    app.component('ExampleCards', ExampleCards)
    app.component('InstallCommand', InstallCommand)
  }
} satisfies Theme
