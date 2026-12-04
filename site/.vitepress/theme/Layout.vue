<script setup lang="ts">
import DefaultTheme from 'vitepress/theme'
import settings from '../../site.config.json'
import Wordmark from './components/Wordmark.vue'
const { Layout } = DefaultTheme
</script>

<template>
  <Layout>
    <template #nav-bar-title-before><Wordmark :linked="false" /></template>
    <template #layout-top>
      <div class="announcement"><span>{{ settings.name }} is in early development.</span> <a :href="settings.githubUrl">Follow along on GitHub.</a></div>
    </template>
    <template #doc-before>
      <div class="docs-status">Early development <span>Android first. No public release yet.</span></div>
    </template>
    <template #not-found><main class="not-found"><p class="eyebrow">404</p><h1>This thread ends here.</h1><p>Find your way back to the documentation.</p><a class="button primary" href="/docs/">Read the docs</a></main></template>
  </Layout>
</template>
